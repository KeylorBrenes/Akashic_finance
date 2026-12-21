#!/usr/bin/env bash
# AES — No UTF-8 byte order mark (BOM) in the text files a change adds or edits (2.18.1).
#
# Some tools write UTF-8 with a BOM (Codex's file writing on Windows did, Akashic_finance FL-BUG-001-2), and
# formatters and compilers usually accept it, so nothing caught it until a person read the file. A BOM breaks
# shebangs, makes diffs and concatenations odd, and goes against an .editorconfig "charset = utf-8".
#
# Usage: bash ci/aes-bom.sh [--fix] [<base>]
#   The files that differ from <base> (origin/dev by default): committed, staged, changed and untracked.
#   --fix   removes the BOM from them (only the first three bytes; nothing else changes). The roles may run it.
# Exit: 0 none · 1 files with a BOM (listed) · 2 error.
set -uo pipefail
fix=0; base=origin/dev
for a in "$@"; do case "$a" in --fix) fix=1 ;; *) base=$a ;; esac; done
git rev-parse --git-dir >/dev/null 2>&1 || { echo "aes-bom: not a git repository." >&2; exit 2; }
git rev-parse -q --verify "$base" >/dev/null || base=HEAD
mapfile -d '' -t files < <( { git diff --name-only -z --diff-filter=AMR "$base"...HEAD 2>/dev/null
                         git diff --name-only -z --diff-filter=AMR HEAD 2>/dev/null
                         git ls-files -z --others --exclude-standard; } | sort -zu)
bad=()
for f in "${files[@]}"; do
  [[ -f "$f" && ! -L "$f" ]] || continue
  [[ "$(head -c 3 < "$f" | od -An -tx1 | tr -d ' \n')" == efbbbf ]] || continue
  # Text only: a binary file that happens to start with those bytes is not our business.
  grep -Iq . < "$f" 2>/dev/null || continue
  bad+=("$f")
done
(( ${#bad[@]} )) || { echo "aes-bom: no file with a BOM among ${#files[@]} changed."; exit 0; }
if (( fix )); then
  for f in "${bad[@]}"; do
    tmp=$(mktemp) || exit 2
    if ! tail -c +4 < "$f" > "$tmp" || ! cat "$tmp" > "$f"; then rm -f "$tmp"; exit 2; fi
    rm -f "$tmp"
    echo "aes-bom: BOM removed from $f"
  done
  exit 0
fi
echo "aes-bom: these files start with a UTF-8 BOM; save them as UTF-8 without BOM (bash ci/aes-bom.sh --fix removes it):"
printf '  %s\n' "${bad[@]}"
exit 1
