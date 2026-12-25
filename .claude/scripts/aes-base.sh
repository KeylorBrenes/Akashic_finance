#!/usr/bin/env bash
# AES — Prints the base branch of the current branch: the one aes-wt.sh recorded when it created the
# branch from another one (2.4), or else origin/dev or, in a hotfix,
# origin/main (standard/07 §9). It tells them apart by where the item's specification is
# published: in dev for normal work, in main for a hotfix.
# Usage: base=$(bash .claude/scripts/aes-base.sh)
set -uo pipefail
branch=${1:-$(git rev-parse --abbrev-ref HEAD 2>/dev/null)}
# The base aes-wt.sh recorded when it created the branch from something other than origin/dev (2.4).
recorded=$(git config --get "branch.$branch.aesbase" 2>/dev/null || true)
# Once that branch is merged, the base is the target's again: against the old one, dev's own changes would look like
# this branch's.
if [[ -n "$recorded" ]] && git rev-parse -q --verify "$recorded^{commit}" >/dev/null 2>&1 \
   && ! git merge-base --is-ancestor "$recorded" origin/dev 2>/dev/null; then
  echo "$recorded"; exit 0
fi
item=""
case "$branch" in
  task/*/*)           item=$(cut -d/ -f2 <<< "$branch") ;;
  qa/*)               item=${branch#qa/} ;;
  spec/*-close)       item=${branch#spec/}; item=${item%-close} ;;
  spec/*)             item=${branch#spec/} ;;
esac
if [[ -n "$item" ]]; then
  for base in origin/dev origin/main; do
    if git ls-tree -d --name-only "$base" "specs/$item" 2>/dev/null | grep -q .; then
      echo "$base"; exit 0
    fi
  done
fi
echo origin/dev
