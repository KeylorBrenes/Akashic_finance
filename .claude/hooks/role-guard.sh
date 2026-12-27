#!/usr/bin/env bash
# AES — PreToolUse (Edit|Write|MultiEdit|NotebookEdit). Layer L2.
# Decides by role (agent_type) which repo files it can write.
#   orchestrator (no agent_type): documentation and specifications; NOT code or tests.
#   qa:                           only tests/acceptance/**, specs/<ID>/acceptance-test-plan.md and specs/<ID>/*.verify
#   programmer / mechanic:        only inside the task's surface (branch task/<ID>/<TASK>)
#   mechanic, also:               a T0 on chore/<ID>-… (outside protected paths; inside specs/<ID>/<ID>.scope if there is one)
#   programmer / mechanic, also:  on a train (train/…, 2.18.0), only the files in conflict that aes-train.sh listed
#   verifier and anyone else:     nothing inside the repo
# Outside the repo (e.g. /tmp) there is no restriction: the verifier can create temporary scripts.
set -uo pipefail
# shellcheck source=/dev/null
source "$(dirname "$0")/lib.sh"

aes_read_input
AES_ROLE=$(aes_role)
file=$(aes_get '.tool_input.file_path')
[[ -z "$file" ]] && file=$(aes_get '.tool_input.notebook_path')
[[ -z "$file" ]] && exit 0

cwd=$(aes_get '.cwd'); [[ -z "$cwd" ]] && cwd=$PWD
root=$(aes_repo_root "$(aes_norm "$file")")
[[ -z "$root" ]] && root=$(aes_repo_root "$cwd")
[[ -z "$root" ]] && exit 0
rel=$(aes_rel_path "$file" "$root")
[[ -z "$rel" ]] && exit 0   # outside the repository

case "$AES_ROLE" in
  "")
    if [[ "$rel" =~ ^(src|web|tests)/ ]]; then
      aes_block -r orchestrator-writes-code "the orchestrator does not write code or tests ('$rel')." "delegate to programmer, mechanic or qa."
    fi
    ;;
  qa)
    if [[ ! "$rel" =~ ^tests/acceptance/ && ! "$rel" =~ ^specs/[^/]+/acceptance-test-plan\.md$ && ! "$rel" =~ ^specs/[^/]+/[^/]+\.verify$ ]]; then
      aes_block -r qa-surface "QA only writes in tests/acceptance/, specs/<ID>/acceptance-test-plan.md and specs/<ID>/*.verify ('$rel')." \
        "put it in one of those, or describe the change the other file needs in your report."
    fi
    ;;
  programmer|mechanic)
    if [[ "$rel" =~ $AES_PROTECTED_RE ]]; then
      aes_block -r protected-path "'$rel' is a protected path."
    fi
    branch=$(aes_branch "$root")
    # mechanic consolidates documentation at close: on spec/<ID>-close it can only touch docs/.
    if [[ "$AES_ROLE" == "mechanic" && "$branch" =~ ^spec/[^/]+-close$ ]]; then
      [[ "$rel" =~ ^docs/ ]] && exit 0
      aes_block -r close-surface "on the close branch '$branch' you can only write in docs/ ('$rel')." "write it in docs/, or list the change in your report."
    fi
    # A T0 (04 §10) is the mechanic's on chore/<ID>-…, with no task and no design (2.9.0; before, the short path
    # sent it there and this hook refused it: aes-todo CH-016). Protected paths stay refused above. If the
    # orchestrator published specs/<ID>/<ID>.scope on the branch, the change stays inside it.
    if [[ "$AES_ROLE" == "mechanic" && "$branch" =~ ^chore/([A-Z]+-[0-9]+)- ]]; then
      id=${BASH_REMATCH[1]}
      [[ -f "$root/specs/$id/$id.scope" ]] || exit 0
      aes_in_scope "$rel" "$root/specs/$id/$id.scope" && exit 0
      aes_block -r t0-surface "'$rel' is outside the T0's surface (specs/$id/$id.scope). Do not widen it; explain why you need it."
    fi
    # A train (07 §10.1, 2.18.0): the integration session resolves only the files aes-train.sh left in
    # conflict (.aes/train/scope of the main checkout), keeping what both approved PRs meant.
    if [[ "$branch" == train/* ]]; then
      main=$(dirname "$(git -C "$root" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)")
      [[ -s "$main/.aes/train/scope" ]] && grep -qxF "$rel" "$main/.aes/train/scope" && exit 0
      aes_block -r train-surface "on the train '$branch' you only resolve the files in conflict ($(paste -sd' ' "$main/.aes/train/scope" 2>/dev/null)); '$rel' is not one."
    fi
    scope_rel=$(aes_scope_file "$branch")
    if [[ -z "$scope_rel" ]]; then
      aes_block -r wrong-branch "you are on the branch '$branch'. Implementation only happens on task/<ID>/<TASK> branches (and a T0, the mechanic's, on chore/<ID>-…)."
    fi
    scopes=()
    for s in $scope_rel; do
      [[ -f "$root/$s" ]] || aes_block -r missing-scope "the surface '$s' does not exist. The orchestrator must publish it first."
      scopes+=("$root/$s")
    done
    if ! aes_in_scope "$rel" "${scopes[@]}"; then
      aes_block -r task-surface "'$rel' is outside the task's surface ($scope_rel). Do not widen the scope; explain why you need it."
    fi
    ;;
  *)
    aes_block -r read-only-write "the role '$AES_ROLE' cannot write repository files ('$rel')." "report it as a finding. To test a mutation, python3 .claude/scripts/aes-mutate.py; any other scratch file goes outside the repository."
    ;;
esac
exit 0
