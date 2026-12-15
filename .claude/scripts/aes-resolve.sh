#!/usr/bin/env bash
# AES — Resolves by itself the conflicts that have one right answer, in a merge in progress (2.18.0).
# Shared by aes-sync.sh (bringing dev into a branch) and aes-train.sh (several PRs together).
#
#   docs/backlog.md            row by row, by ID (aes-backlog.mjs merge): only the same row changed differently
#                              on both sides stays
#   AES_UNION_RE files         both sides' lines kept (lists every item appends to)
#   anything git rerere knows  the resolution a person (or an agent) already made for this same conflict
#                              (rerere is turned on for the repository; its records live in .git/rr-cache)
#
# Usage: bash .claude/scripts/aes-resolve.sh <worktree>
# It stages what it resolves and prints, one per line, the files still in conflict with their owner:
#   <file><TAB><owner>        owner: qa | orchestrator | programmer
# Exit: 0 nothing left · 1 files left (listed) · 2 error.
set -uo pipefail
wt=${1:?usage: aes-resolve.sh <worktree>}
root=$(cd "$(git -C "$wt" rev-parse --git-common-dir)/.." && pwd)
g() { git -C "$wt" "$@"; }
union_re=$(sed -nE 's/^AES_UNION_RE="?([^"]*)"?.*/\1/p' "$root/.claude/aes.env" 2>/dev/null | tail -n1)
union_re=${union_re:-'^(specs/active-stories\.txt|docs/(harness-findings|feature-map)\.md)$'}

mapfile -t files < <(g diff --name-only --diff-filter=U)
left=()
for f in "${files[@]}"; do
  [[ -z "$f" ]] && continue
  # rerere may have replayed a known resolution in the file already (rerere.autoupdate stages it then).
  if ! grep -qE '^(<<<<<<<|>>>>>>>)( |$)' "$wt/$f" 2>/dev/null && g rerere status 2>/dev/null | grep -qxF "$f"; then
    g add -- "$f"; echo "✓ $f: a resolution rerere already knew" >&2; continue
  fi
  tmp=$(mktemp -d)
  g show ":1:$f" > "$tmp/base" 2>/dev/null || : > "$tmp/base"
  if ! g show ":2:$f" > "$tmp/ours" 2>/dev/null || ! g show ":3:$f" > "$tmp/theirs" 2>/dev/null; then
    rm -rf "$tmp"; left+=("$f"); continue   # added or deleted on one side: a person decides
  fi
  if [[ "$f" == docs/backlog.md ]] && node "$root/.claude/scripts/aes-backlog.mjs" merge "$tmp/base" "$tmp/ours" "$tmp/theirs" 2>/dev/null; then
    cp "$tmp/ours" "$wt/$f"; g add -- "$f"; echo "✓ $f: merged row by row" >&2
  elif [[ "$f" =~ $union_re ]]; then
    git merge-file --union "$tmp/ours" "$tmp/base" "$tmp/theirs"
    cp "$tmp/ours" "$wt/$f"; g add -- "$f"; echo "✓ $f: both sides' rows kept" >&2
  else
    left+=("$f")
  fi
  rm -rf "$tmp"
done
(( ${#left[@]} )) || exit 0
for f in "${left[@]}"; do
  case "$f" in
    tests/acceptance/*) who=qa ;;
    docs/*|specs/*) who=orchestrator ;;
    *) who=programmer ;;
  esac
  printf '%s\t%s\n' "$f" "$who"
done
exit 1
