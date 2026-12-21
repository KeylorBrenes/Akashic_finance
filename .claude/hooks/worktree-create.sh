#!/usr/bin/env bash
# AES — WorktreeCreate: the subagent works on the real work branch, not on a temporary
# branch (standard/06 §10). It replaces Claude Code's default logic.
#
# The orchestrator names the branch before delegating:  bash .claude/scripts/aes-wt.sh delegate <branch>
# Consume a single pending delegation from this session.
set -uo pipefail

input=$(cat)
root=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)")
[[ -n "$root" && -d "$root" ]] || { echo "AES worktree-create: repository not found." >&2; exit 1; }

AES_SESSION_ID=$(jq -er '.session_id' <<< "$input") || exit 1
export AES_SESSION_ID
branch=$(python3 "$root/.claude/scripts/aes-lease.py" take) || exit 1
if ! path=$(bash "$root/.claude/scripts/aes-wt.sh" open "$branch" --deps); then
  python3 "$root/.claude/scripts/aes-lease.py" release "$branch"
  echo "AES worktree-create: could not open the worktree of $branch." >&2
  exit 1
fi
printf '%s\n' "$path"
