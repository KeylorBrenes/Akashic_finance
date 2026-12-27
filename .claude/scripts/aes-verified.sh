#!/usr/bin/env bash
# AES — Records the verifier's result on a task PR's commit (2.7, standard/07 §10): the commit status
# "aes/verifier". With the approval as the acceptance and the merge automatic, an approval given before the
# verifier's PASS must not merge the task (06 §8): aes-flow.yml turns automatic merge on for a task PR only
# when its commit has "aes/verifier" = success, and does it by itself when the PASS comes after the approval.
#
# The orchestrator runs it with the agents' identity (agent-gh.sh). With --report (2.26.0, a PASS always needs it) it
# first checks that the report shows the proof this kind of change asks for (aes-proof.mjs), then publishes it on the PR, then
# records the result. The status belongs to the commit the verifier checked: a new commit of the PR's own
# needs a new verification; bringing dev in does not (aes-own-diff.sh).
#
# Usage: bash .claude/scripts/aes-verified.sh <PR number> --report <file> [--fail] [--sha <commit verified>]
set -euo pipefail
pr=${1:?Usage: aes-verified.sh <PR number> --report <file> [--fail] [--sha <commit>]}; shift
state=success; sha=""; report=""
while (( $# )); do
  case "$1" in
    --fail) state=failure ;;
    --sha) sha=$2; shift ;;
    --report) report=$(realpath "${2:?--report <file>}"); shift ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done
root=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
gh() { bash "$root/.claude/scripts/agent-gh.sh" "$@"; }
slug=$(git -C "$root" remote get-url origin | sed -nE 's#.*github\.com[:/]([^/]+/[^/.]+)(\.git)?$#\1#p')
[[ -n "$sha" ]] || sha=$(gh api "repos/$slug/pulls/$pr" --jq .head.sha)
# The local review belongs to this exact task HEAD. A stale or incomplete review cannot publish PASS.
if [[ $state == success ]]; then
  # The verifier's worktree can already be gone. Read its record from the shared Git directory.
  branch=$(gh api "repos/$slug/pulls/$pr" --jq .head.ref)
  bash "$root/.claude/scripts/aes-ocr.sh" status --verified "$branch" "$sha"
  if [[ -z "$report" ]]; then
    echo "✗ A PASS is recorded with the verifier's report: aes-verified.sh $pr --report <file> (the file the verifier left, or its report word for word)." >&2; exit 1
  fi
  if [[ $branch == task/* ]] && ! out=$(cd "$root" && node .claude/scripts/aes-proof.mjs check "$branch" "$report" --pass); then
    echo "$out" >&2
    echo "✗ Not recorded. Send it back to the verifier (V1r) with these lines; do not complete the report yourself." >&2; exit 1
  fi
fi
if [[ -n "$report" ]]; then
  # Once per report, so running this again after a refused status does not repeat the comment.
  mark="$root/.aes/published/$pr-$(git hash-object "$report")"
  if [[ ! -e "$mark" ]]; then
    gh pr comment "$pr" --body-file "$report" >/dev/null || { echo "✗ The report could not be published on #$pr." >&2; exit 1; }
    mkdir -p "${mark%/*}"; : > "$mark"; echo "Report published on #$pr."
  fi
fi
if [[ $state == success ]]; then desc="PASS: the verifier's report is on the PR"; else desc="FAIL: see the verifier's report on the PR"; fi
if ! err=$(gh api "repos/$slug/statuses/$sha" -f state="$state" -f context=aes/verifier -f description="$desc" \
  -f target_url="https://github.com/$slug/pull/$pr" --silent 2>&1); then
  if grep -q '403' <<< "$err"; then
    echo "✗ GitHub refused it (403): the agents' app lacks \"Commit statuses: Read and write\". The human sets it in the app's settings (Permissions → Repository permissions) and accepts the change in the installation; then run this again. Until then the task cannot merge (aes/verifier is a required check)." >&2
  else echo "✗ aes/verifier could not be recorded: $err" >&2; fi
  exit 1
fi
echo "aes/verifier = $state on ${sha:0:7} (#$pr)."
