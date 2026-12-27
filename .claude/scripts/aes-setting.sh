#!/usr/bin/env bash
# AES — Changes one setting of .claude/aes.env in one go (2.26.0; before, inside aes-record.sh): a T0 chore (04 §10) with
# no backlog row, on a branch and a worktree of its own. The agents' app opens the PR, YOUR gh approves it (that you run
# this is the acceptance), it merges when CI is green, and this checkout pulls dev. If CI fails or 20 minutes pass, it
# stops and says where. It is the human's: aes-record.sh and aes-approvals.sh call it.
#
# Usage: bash .claude/scripts/aes-setting.sh <NAME> <value> <script that calls it> "<comment, if the setting is new>"
set -uo pipefail
(( $# == 4 )) || { sed -n '2,7p' "$0" >&2; exit 2; }
name=$1 to=$2 by=$3 comment=$4
root=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
cd "$root" || exit 2
env_file=.claude/aes.env base=origin/dev
if ! { command -v gh >/dev/null && gh auth status >/dev/null 2>&1; }; then echo "✗ Your gh is not signed in (gh auth login): it approves the PR." >&2; exit 1; fi
[[ "$(git rev-parse --abbrev-ref HEAD)" == dev ]] || { echo "✗ The main checkout is not on dev." >&2; exit 1; }
git fetch -q origin 2>/dev/null || true
lang=$(git show "$base:$env_file" 2>/dev/null | sed -nE 's/^AES_LANG="?([a-z]+)"?.*/\1/p' | head -n1)
# No backlog row (2.19.2): the backlog is the project's, and how AES works is not product work (04 §10).
slug=$(tr 'A-Z_' 'a-z-' <<< "$name"); branch="chore/${slug}-$to"; wt="$root/.aes/worktrees/${branch//\//-}"
git worktree add -q -b "$branch" "$wt" "$base" || exit 1
trap 'git worktree remove --force "$wt" 2>/dev/null; true' EXIT
if grep -qE "^#?[[:space:]]*$name=" "$wt/$env_file"; then sed -i -E "s/^#?[[:space:]]*$name=.*/$name=\"$to\"/" "$wt/$env_file"
else printf '\n# %s\n%s="%s"\n' "$comment" "$name" "$to" >> "$wt/$env_file"; fi
git -C "$wt" add "$env_file"
git -C "$wt" commit -q -m "chore: $name=$to" || exit 1
git -C "$wt" push -q -u origin "$branch" || { echo "✗ git push failed." >&2; exit 1; }
# The agents' app opens it, so your approval counts (nobody approves their own PR); without the app, yours.
body="T0 (AES 04 §10): \`$name=$to\`, from \`$by\`. CI is the check and the approval is the acceptance."
[[ $lang == es ]] && body="T0 (AES 04 §10): \`$name=$to\`, desde \`$by\`. La CI es la verificación y la aprobación es la aceptación."
url=$(bash .claude/scripts/agent-gh.sh pr create --base dev --head "$branch" --title "chore: $name=$to" --body "$body" 2>/dev/null) \
  || url=$(gh pr create --base dev --head "$branch" --title "chore: $name=$to" --body "$body") || exit 1
pr=${url##*/}; echo "✓ $url"
gh pr review "$pr" --approve >/dev/null 2>&1 && echo "✓ approved with your gh" \
  || echo "⚠ Your gh could not approve it (is it your own PR?): approve or merge it on GitHub; this keeps waiting."
gh pr merge "$pr" --auto --merge >/dev/null 2>&1 || true   # aes-flow.yml does it too; a merge queue takes it
state=""
for (( i = 0; i < ${AES_SETTING_TRIES:-120}; i++ )); do
  state=$(gh pr view "$pr" --json state,mergeable --jq '.state' 2>/dev/null)
  [[ $state == MERGED ]] && break
  [[ $state == CLOSED ]] && { echo "✗ The PR was closed without merging." >&2; exit 1; }
  bash .claude/scripts/aes-ci.sh "$pr" --once >/dev/null 2>&1; rc=$?
  (( rc == 1 )) && { echo "✗ CI is red on $url: look at it there." >&2; exit 1; }
  (( i % 6 == 0 )) && echo "  … waiting for CI and the merge ($((i / 3)) min)"
  sleep "${AES_SETTING_WAIT:-10}"
done
[[ $state == MERGED ]] || { echo "✗ Not merged after 20 minutes: $url" >&2; exit 1; }
git pull -q --ff-only origin dev && echo "✓ merged; dev pulled: $name=$to"
git worktree remove --force "$wt" 2>/dev/null; git branch -q -D "$branch" 2>/dev/null || true
