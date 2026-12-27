#!/usr/bin/env bash
# AES — Did a PR's own changes stay the same between two of its commits? (2.7)
#
# When dev moves, aes-flow.yml brings it into each open PR (the base moves, the PR's own work does not).
# GitHub's "dismiss stale approvals" would then dismiss the human's approval, and the automatic merge would
# wait for a second one that reviews nothing new. AES keeps the approval and the aes:* labels when the PR's
# own diff — each commit against its merge base with the target — is the same, and drops them otherwise.
#
# The patch id counts the lines around a change, so another task that touched a line next to it made it look new,
# and it was verified again (2.26.0, a sandbox with two tasks on one file). So first: is <after> exactly what git
# makes by merging the target into <before>, with nothing written by hand? A conflict solved by someone is not.
#
# Usage: aes-own-diff.sh <before> <after> <target ref>   → exit 0 if the own diff is the same, 1 if not
# (or if it cannot be told: a force push that lost <before>, a missing ref).
set -uo pipefail
before=$1 after=$2 target=$3
git cat-file -e "$before^{commit}" 2>/dev/null || exit 1
git cat-file -e "$after^{commit}" 2>/dev/null || exit 1
if mb=$(git merge-base "$target" "$after" 2>/dev/null) &&
   merged=$(git merge-tree --write-tree "$before" "$mb" 2>/dev/null) &&   # exit 1 on a conflict; git 2.38 or later
   [[ "$merged" == "$(git rev-parse "$after^{tree}")" ]]; then exit 0; fi
own() {  # the patch id of a commit's changes against its merge base with the target
  local mb; mb=$(git merge-base "$target" "$1" 2>/dev/null) || return 1
  git diff "$mb" "$1" | git patch-id --stable | cut -d' ' -f1
}
a=$(own "$before") || exit 1
b=$(own "$after") || exit 1
[[ -n "$a" && "$a" == "$b" ]]
