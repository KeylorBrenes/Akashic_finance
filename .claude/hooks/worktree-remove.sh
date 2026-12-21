#!/usr/bin/env bash
# AES — WorktreeRemove: closes the subagent's worktree when it finishes.
# The commits stay on the work branch; only the directory is removed. If uncommitted changes
# were left, the worktree is kept so the orchestrator can review them (nothing is lost).
set -uo pipefail

input=$(cat)
root=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)")
path=$(jq -r '.worktree_path // .path // empty' <<< "$input" 2>/dev/null)
[[ -n "$path" && -e "$path/.git" ]] || exit 0
AES_SESSION_ID=$(jq -er '.session_id' <<< "$input") || exit 1
export AES_SESSION_ID
branch=$(git -C "$path" branch --show-current) || exit 1
[[ "$path" -ef "$(bash "$root/.claude/scripts/aes-wt.sh" path "$branch")" ]] || exit 1
python3 "$root/.claude/scripts/aes-lease.py" gate "$branch" "$path" >/dev/null || exit 1
bash "$root/.claude/scripts/aes-wt.sh" close "$branch" || echo "AES: kept $path for inspection" >&2
python3 "$root/.claude/scripts/aes-lease.py" release "$branch"
