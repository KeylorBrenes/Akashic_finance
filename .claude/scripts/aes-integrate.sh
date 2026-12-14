#!/usr/bin/env bash
# AES — An item's tasks together, before the last PR (2.12.0).
#
# Tasks that depend only on the contract run at the same time, each on its own branch from dev, so no
# programmer sees the item's acceptance tests pass: each has half of it. Putting them together in a temporary
# branch and running @<ID> finds a contradiction between them before the last task's PR, not at the
# verifier (aes-todo US-009: a note against the plan's contract, found only when the two tasks met; US-027
# did it by hand and passed at the first try).
#
# It merges origin/dev and every task branch of the item (task/<ID>/*, from origin, or local if it is not
# pushed) into a temporary worktree, runs the command there, and removes it. Nothing is pushed.
#
# Usage (the orchestrator's): bash .claude/scripts/aes-integrate.sh <ID> [-- <command>]
#   default command: the item's acceptance, with the servers lock
# Exit: the command's; 3 if the task branches conflict with each other (the files are listed).
set -uo pipefail
id=${1:?Usage: aes-integrate.sh <ID> [-- <command>]}; shift
[[ "${1:-}" == -- ]] && shift
root=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
cd "$root" || exit 2
git fetch -q --prune origin 2>/dev/null || true
mapfile -t refs < <( { git for-each-ref --format='%(refname:short)' "refs/remotes/origin/task/$id/"
                       git for-each-ref --format='%(refname:short)' "refs/heads/task/$id/"; } \
                     | sed 's#^origin/##' | sort -u)
(( ${#refs[@]} )) || { echo "✗ No task branch of $id (task/$id/*)." >&2; exit 2; }
wt="$root/.aes/worktrees/integrate-$id-$$"
git worktree add -q --detach "$wt" origin/dev || exit 2
trap 'git worktree remove --force "$wt" 2>/dev/null; git worktree prune 2>/dev/null' EXIT
for b in "${refs[@]}"; do
  ref="origin/$b"; git rev-parse -q --verify "$ref" >/dev/null || ref=$b
  # The local branch wins if it is ahead of its remote (work not pushed yet).
  if git rev-parse -q --verify "refs/heads/$b" >/dev/null && ! git merge-base --is-ancestor "refs/heads/$b" "$ref" 2>/dev/null; then ref=$b; fi
  if ! git -C "$wt" -c user.name=aes -c user.email=aes@localhost merge -q --no-edit "$ref" >/dev/null 2>&1; then
    echo "✗ $b conflicts with the tasks merged before it:"
    git -C "$wt" diff --name-only --diff-filter=U | sed 's/^/  /'
    exit 3
  fi
  echo "✓ $b ($(git rev-parse --short "$ref"))"
done
if (( $# )); then cmd=("$@")
else cmd=(bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@$id(?![\w-])"); fi
echo "In the tasks together: ${cmd[*]}"
# The dependencies are not in the new worktree: link the main checkout's ones (they come from dev's lockfiles).
while IFS= read -r nm; do
  rel=${nm#"$root"/}; [[ -e "$wt/$rel" ]] || ln -s "$nm" "$wt/$rel" 2>/dev/null || true
done < <(find "$root" -maxdepth 3 -name node_modules -type d -not -path '*/.aes/*' -prune 2>/dev/null)
(cd "$wt" && "${cmd[@]}")
