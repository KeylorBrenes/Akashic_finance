#!/usr/bin/env bash
# AES — Brings dev into a branch, resolving by itself what is only "both added rows" (2.9.2).
#
# Two items that close at the same time both add a row to the same lists (specs/active-stories.txt, the
# metrics table of docs/harness-findings.md, docs/feature-map.md): git calls that a conflict, and the second
# close PR is born unmergeable. GitHub runs no workflow on a PR in conflict, so it shows "Checks awaiting
# conflict resolution" and nothing else (aes-todo #101). Keeping both rows is the answer, every time.
#
# This merges origin/<base> into the branch, in its worktree, with a merge commit:
#   - a conflict only in files that match AES_UNION_RE: both sides' lines are kept (git merge-file --union),
#     the merge is committed and pushed;
#   - a conflict in docs/backlog.md (2.17.0): merged row by row (aes-backlog.mjs merge): items that changed
#     different rows, or added rows or notes at the same place, are not a conflict; only the same row
#     changed differently on both sides is left to the orchestrator;
#   - a conflict anywhere else: the merge is undone and the files are listed, with who resolves each one
#     (docs/ and specs/: the orchestrator; tests/acceptance/: QA; the rest: the programmer that owns it).
#
# Usage (the orchestrator's): bash .claude/scripts/aes-sync.sh <branch> [<base>] [--no-push]
#   --prepare: preview the local branch and sync only conflicts, without pushing.
#   base: dev by default. Exit 0 merged (or nothing to bring), 1 conflicts left for their owner, 2 error.
set -uo pipefail
branch=${1:?Usage: aes-sync.sh <branch> [<base>] [--no-push]}; shift
base=dev; push=1; prepare=0
for a in "$@"; do case "$a" in --prepare) prepare=1; push=0 ;; --no-push) push=0 ;; *) base=$a ;; esac; done
root=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
union_re=$(sed -nE 's/^AES_UNION_RE="?([^"]*)"?.*/\1/p' "$root/.claude/aes.env" 2>/dev/null | tail -n1)
union_re=${union_re:-'^(specs/active-stories\.txt|docs/(harness-findings|feature-map)\.md)$'}

git -C "$root" fetch -q origin "$base" 2>/dev/null || { echo "✗ Could not fetch origin/$base." >&2; exit 2; }
# A task branch may exist only here, not yet on origin (2.11.0: aes-wt.sh delegate sends it here).
ref="origin/$branch"
git -C "$root" fetch -q origin "$branch" 2>/dev/null || ref=$branch
git -C "$root" rev-parse -q --verify "$ref" >/dev/null || { echo "✗ No branch $branch here or on origin." >&2; exit 2; }
if (( prepare )); then
  # Work against the actual local tip, even when a previous push exists.
  ref=$branch
  git -C "$root" show-ref --verify --quiet "refs/heads/$branch" || exit 2
  git -C "$root" merge-tree --write-tree "origin/$base" "$ref" >/dev/null
  rc=$?
  if (( rc == 0 )); then echo "Clean merge preview for $branch"; exit 0; fi
  (( rc == 1 )) || exit 2
fi
if git -C "$root" merge-base --is-ancestor "origin/$base" "$ref"; then echo "✓ $branch already has origin/$base."; exit 0; fi
wt=$(bash "$root/.claude/scripts/aes-wt.sh" open "$branch") || exit 2
g() { git -C "$wt" "$@"; }
[[ $ref == origin/* ]] && { g merge --ff-only -q "$ref" 2>/dev/null || true; }   # the worktree may be behind its remote

if [[ -n "$(g status --porcelain)" ]] || g rev-parse -q --verify MERGE_HEAD >/dev/null; then
  echo "AES: preserve pending work before syncing $branch" >&2; exit 2
fi
if g -c rerere.enabled=true -c rerere.autoupdate=true merge --no-edit -q "origin/$base" >/dev/null 2>&1; then
  echo "✓ origin/$base merged into $branch, with no conflict."
else
  mapfile -t files < <(g diff --name-only --diff-filter=U)
  if (( ! ${#files[@]} )); then
    # git rerere replayed every resolution already (rerere.autoupdate stages them): nothing left to do.
    if g rev-parse -q --verify MERGE_HEAD >/dev/null && ! g diff --cached --check >/dev/null 2>&1 | grep -q .; then
      echo "✓ every conflict had a resolution git rerere already knew: $(g diff --cached --name-only | paste -sd' ')"
    else
      g merge --abort 2>/dev/null; echo "✗ The merge failed without conflicts: run it by hand to see why." >&2; exit 2
    fi
  fi
  # The backlog row by row, the append-only lists, and what rerere already knows (aes-resolve.sh, 2.18.0).
  left=()
  while IFS=$'\t' read -r f _; do [[ -n "$f" ]] && left+=("$f"); done < <(bash "$root/.claude/scripts/aes-resolve.sh" "$wt")
  if (( ${#left[@]} )); then
    g merge --abort
    echo "✗ Conflicts that need their owner (the merge was undone; the branch is as it was):"
    for f in "${left[@]}"; do
      case "$f" in
        tests/acceptance/*) who="QA" ;;
        docs/*|specs/*) who="the orchestrator" ;;
        *) who="the programmer (or the mechanic) of the task that owns it" ;;
      esac
      echo "  $f — $who"
    done
    echo "  Delegate the owner on $branch (aes-wt.sh delegate): \"git merge --no-edit origin/$base; resolve your files keeping"
    echo "  what both sides meant; your checks; git add (and git commit --no-edit, unless you are QA). Do not push.\""
    echo "  Then commit it if QA did it, and push it yourself (git push origin $branch)."
    echo "  Files of more than one owner: coordinate one resolution and have each owner review their files."
    exit 1
  fi
  g commit -q --no-edit || { echo "✗ Could not commit the merge." >&2; exit 2; }
  echo "✓ origin/$base merged into $branch (rows kept on both sides)."
fi
if (( push )); then
  if g push -q origin "HEAD:$branch"; then echo "✓ pushed: CI runs on the PR again."; else echo "✗ git push failed." >&2; exit 2; fi
fi
bash "$root/.claude/scripts/aes-wt.sh" close "$branch" >/dev/null 2>&1 || true
exit 0
