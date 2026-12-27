#!/usr/bin/env bash
# AES — Who approves the PRs (2.26.0, standard/00 §8): AES_APPROVALS in .claude/aes.env.
#
#   all   you approve every PR (what the variables AES_AUTOMERGE_T0 and AES_AUTOMERGE_PLAN turn on is still the flow's).
#   ends  you approve the two ends of each item, its contract (the qa/ PR: story, criteria, tests, tasks) and its close,
#         after trying the demo, and the flow approves what is between them: each task with the verifier's PASS and
#         its report on the PR, the technical plan, and T0. What changes the rules (ci/, .github/, .claude/), goes to
#         main, or carries the label aes:human is still yours.
#
# Usage (the human's, from the main checkout on dev; no agent and no model tokens):
#   bash .claude/scripts/aes-approvals.sh            the mode, what is missing for "ends", and who approves each open PR
#   bash .claude/scripts/aes-approvals.sh ends|all   changes it in one go (aes-setting.sh: a PR your gh approves). "ends"
#        also lets GitHub Actions approve PRs, which needs a gh session that administers the repository.
set -uo pipefail
root=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
cd "$root" || exit 2
git fetch -q origin 2>/dev/null || true
envv() { git show "origin/dev:.claude/aes.env" 2>/dev/null | sed -nE "s/^$1=\"?([^\"]*)\"?.*/\1/p" | tail -n1; }
mode=$(envv AES_APPROVALS); mode=${mode:-all}
slug=$(git remote get-url origin 2>/dev/null | sed -nE 's#.*github\.com[:/]([^/]+/[^/]+)$#\1#p' | sed 's/\.git$//')

missing() {   # what "ends" needs and dev or the repository does not have, one per line (never grep -q after a pipe: pipefail)
  git show origin/dev:ci/aes-flow.sh 2>/dev/null | grep AES_APPROVALS >/dev/null || echo "dev's ci/aes-flow.sh is older than AES 2.26.0: aes-update.sh first"
  git show origin/dev:.github/workflows/aes-flow.yml 2>/dev/null | grep 'dev-green' >/dev/null || echo "dev's aes-flow.yml is older than AES 2.26.0: aes-update.sh first"
  [[ "$(envv AES_IDENTITY)" != personal ]] || echo "AES_IDENTITY=personal: the PRs are opened by you, so nothing can merge by itself (it needs the agents' app)"
  git show origin/dev:.github/CODEOWNERS 2>/dev/null | grep -E '^/specs/\*/plan\.md[[:space:]]*$' >/dev/null || echo "CODEOWNERS still asks for you on the technical plan (aes-flow-setup.sh --plan says the lines): those PRs will keep waiting for you"
  [[ -n "$slug" ]] || { echo "origin is not a GitHub repository"; return; }
  # GitHub runs the schedule, "status" and "workflow_run" from the default branch, whatever dev has.
  [[ "$(gh api "repos/$slug" --jq .default_branch 2>/dev/null)" == dev ]] || echo "the repository's default branch is not dev (Settings → General): GitHub would run an older aes-flow.yml"
  gh variable get AES_APP_ID -R "$slug" >/dev/null 2>&1 || echo "the agents' app is not in the CI (AES_APP_ID): aes-flow-setup.sh"
  if [[ "$(envv AES_IDENTITY)" != personal ]]; then
    local why; why=$(bash .claude/scripts/gh-app-token.sh --reaches "$slug" 2>&1 >/dev/null)
    [[ $? -ne 4 ]] || echo "$why"
  fi
}

case "${1:-status}" in
  status)
    echo "AES_APPROVALS=$mode"
    if [[ $mode == ends ]]; then echo "You approve each item's contract (qa/) and its close; the flow approves the rest with its checks."
    else echo "You approve every PR. bash .claude/scripts/aes-approvals.sh ends: only the contract and the close of each item."; fi
    missing | sed 's/^/⚠ /'
    for n in $(gh api "repos/$slug/pulls?state=open&per_page=50" --jq '.[] | select(.draft | not) | .number' 2>/dev/null); do
      printf '  #%-5s %s\n' "$n" "$(GITHUB_REPOSITORY=$slug GH_TOKEN=${GH_TOKEN:-$(gh auth token)} bash ci/aes-flow.sh who "$n")"
    done ;;
  ends|all)
    [[ "$1" == "$mode" ]] && { echo "AES_APPROVALS is already $1."; exit 0; }
    if [[ $1 == ends ]]; then
      lacks=$(missing)
      if grep -vq '^CODEOWNERS' <<< "${lacks:-CODEOWNERS}"; then printf '✗ Not yet:\n' >&2; while IFS= read -r l; do printf '  - %s\n' "$l"; done <<< "$lacks" >&2; exit 1; fi
      [[ -z "$lacks" ]] || echo "⚠ $lacks"
      if gh api -X PUT "repos/$slug/actions/permissions/workflow" -F can_approve_pull_request_reviews=true --silent 2>/dev/null; then echo "✓ GitHub Actions may approve PRs"
      else echo "✗ GitHub Actions may not approve PRs, and your session could not change it: Settings → Actions → General → \"Allow GitHub Actions to create and approve pull requests\"." >&2; exit 1; fi
      gh label create aes:human -R "$slug" --color FBCA04 --description "The human approves this PR (AES 00 §8)" --force >/dev/null 2>&1
    fi
    bash .claude/scripts/aes-setting.sh AES_APPROVALS "$1" aes-approvals.sh "Who approves the PRs (2.26.0, 00 §8): all = the human, every one; ends = the human the contract and the close (aes-approvals.sh)." ;;
  *) echo "Usage: aes-approvals.sh [status|ends|all]" >&2; exit 2 ;;
esac
