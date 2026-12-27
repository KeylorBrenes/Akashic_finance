#!/usr/bin/env bash
# shellcheck disable=SC1091  # ci/stack.sh, the project's adapter, is sourced for its functions
# AES — Each commit of the branch passes the quick checks on its own (2.12.0). AES-owned.
#
# AES merges with merge commits, so every commit of a task reaches dev: a commit that does not build breaks
# a bisect and a revert. The verifier kept finding them (aes-todo US-009 F-2, US-027 F-2), and CI only checks
# the branch's tip. This checks out each commit of the branch in place and runs the adapter's stack_quick
# (lint, typecheck, format: seconds, no tests), then goes back to where it was.
#
# The role runs `--now` before each commit (the work about to be committed: that is what prevents it), and the
# whole check before its report when the branch has more than one commit (programmer, mechanic). The whole
# check needs a clean working tree. A project without stack_quick in ci/stack.sh gets a message and exit 0: add one with
# the aes-stack skill (for example: the comment width, `cargo fmt --check`, `cargo check`, the web's lint and
# typecheck; never the tests).
#
# Usage: bash ci/aes-each-commit.sh --now          stack_quick on the working tree, before a commit
#        bash ci/aes-each-commit.sh [<base>]      every commit since <base> (origin/dev by default)
# Exit 0 every commit passes · 1 one does not (it names it) · 2 cannot run (dirty tree…).
set -uo pipefail
base=${1:-origin/dev}
cd "$(git rev-parse --show-toplevel)" || exit 2
if ! ( set +u; source ci/stack.sh functions >/dev/null 2>&1; declare -F stack_quick >/dev/null ); then
  echo "aes-each-commit: ci/stack.sh has no stack_quick (lint, typecheck, format; seconds). Add one with the aes-stack skill."
  exit 0
fi
if [[ $base == --now ]]; then
  if ( set +u; source ci/stack.sh functions >/dev/null 2>&1; stack_quick ); then echo "✓ stack_quick: this can be committed on its own."; exit 0; fi
  echo "✗ stack_quick fails: a commit of this would not build on its own. Fix it, or commit it together with what it needs."; exit 1
fi
[[ -z "$(git status --porcelain --untracked-files=no)" ]] || { echo "✗ aes-each-commit: commit or discard your changes first." >&2; exit 2; }
mapfile -t commits < <(git rev-list --reverse --no-merges "$base..HEAD")
(( ${#commits[@]} > 1 )) || { echo "aes-each-commit: one commit or none: the branch's checks already cover it."; exit 0; }
back=$(git symbolic-ref -q --short HEAD || git rev-parse HEAD)
# A log of its own (Akashic_finance FL-CH-018): two roles checking at once wrote in the same file.
log=$(mktemp)
trap 'git checkout -q "$back"; rm -f "$log"' EXIT
rc=0
for c in "${commits[@]:0:${#commits[@]}-1}"; do   # the tip is what validate.sh and CI check
  git checkout -q --detach "$c" || { rc=2; break; }
  if ( set +u; source ci/stack.sh functions >/dev/null 2>&1; stack_quick ) > "$log" 2>&1; then
    echo "✓ ${c:0:7} $(git log -1 --format=%s "$c")"
  else
    echo "✗ ${c:0:7} $(git log -1 --format=%s "$c") does not pass stack_quick on its own:"
    tail -n 15 "$log" | sed 's/^/    /'
    rc=1
  fi
done
(( rc == 0 )) && echo "aes-each-commit: every commit passes on its own."
(( rc == 1 )) && echo "History is not rewritten (the hook refuses it): say it in your report, so the verifier and the orchestrator know. Next time, run --now before each commit."
exit $rc
