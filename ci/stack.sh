#!/usr/bin/env bash
# AES — The project's stack adapter (standard/05 §14, 2.5). The ONLY place that knows the stack.
#
# AES's scripts and workflows know no language: they call this adapter. The orchestrator writes it at
# inception with the aes-stack skill (recipes in .claude/skills/aes-stack/references/ecosystems.md) and
# changes it, in a spec/ PR, before the first code of a new ecosystem or language arrives. ci/stack-check.sh
# (AES) fails CI if the repository contains an ecosystem or a language this file does not declare, if a
# declared package ecosystem has no audit, or if a declared tool is missing: the stack never fails open.
#
# Contract:
#   ECOSYSTEMS    the package managers in use (ids of ci/ecosystems.tsv, kind pkg)
#   LANGUAGES     the source languages in use (ids, kind lang)
#   TOOLS         the commands the functions below need (checked by stack-check.sh and aes-doctor.sh)
#   <eco>_audit   one per ecosystem: receives the tracked files of that ecosystem (manifests and
#                 lockfiles) as arguments; exit ≠ 0 if there are vulnerabilities at AES_AUDIT_LEVEL
#   stack_validate  build, lint and tests of everything (what `bash ci/validate.sh` runs)
#   stack_setup   optional: local installs a fresh clone needs (npm ci…). CI installs runtimes with
#                 .github/actions/aes-stack (the same action in aes.yml and aes-audit.yml)
#
# Libraries and frameworks inside an ecosystem (Material UI, Ant Design, Rails, Expo…) change nothing
# here: the ecosystem's validate and audit already cover them.
#
# Usage: bash ci/stack.sh validate | audit | setup | declared | tools | functions
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 2

# ---------- The project's declaration (the example: Node for the web and the acceptance tests) ----------
ECOSYSTEMS=(npm)
LANGUAGES=(typescript javascript)
TOOLS=(node npm)

# npm: each folder with a lockfile (they arrive as arguments: manifests and lockfiles of npm).
npm_audit() {
  local f status=0
  for f in "$@"; do
    [[ "$f" == *package-lock.json ]] || continue
    echo "== npm audit --audit-level=${AES_AUDIT_LEVEL:-high} ($(dirname "$f"))"
    npm audit --prefix "$(dirname "$f")" --audit-level="${AES_AUDIT_LEVEL:-high}" || status=1
  done
  return $status
}

stack_setup() {
  local f
  for f in $(git ls-files -- '*package-lock.json' | grep -vE '(^|/)node_modules/|^\.claude/|^\.opencode/'); do
    npm ci --prefix "$(dirname "$f")" --no-audit --no-fund
  done
}

# Optional (2.12.0): the quick checks, seconds and no tests (lint, typecheck, format, the comment width), that
# every commit must pass on its own. ci/aes-each-commit.sh runs it before each commit and over a branch.
# stack_quick() {
#   bash ci/aes-comment-width.sh 100 src || return 1
#   (cd web && npm run lint && npx tsc --noEmit) || return 1
# }

stack_validate() {
  # One block per part of the product. Every command that exists must pass; none is optional in silence.
  # Comments past the project's width (formatters do not wrap them; aes-harness, item 7):
  # bash ci/aes-comment-width.sh 100 src || return 1
  if [[ -f web/package.json ]]; then
    (cd web && npm ci --no-audit --no-fund && npm run lint && npm test --if-present && npm run build) || return 1
  fi
}
# ---------- end of the project's declaration ----------

# Below: the contract's mechanics. Do not adapt.
files_of() {  # the tracked files of a package ecosystem, by ci/ecosystems.tsv
  local re
  re=$(awk -F'\t' -v id="$1" '$1 == id && $2 == "pkg" { print $3 }' ci/ecosystems.tsv)
  [[ -n "$re" ]] || return 0
  git ls-files | grep -E "$re" | grep -vE '(^|/)node_modules/|^\.claude/|^\.opencode/|^\.aes/' || true
}

case "${1:-}" in
  validate) stack_validate ;;
  setup) declare -F stack_setup >/dev/null && stack_setup ;;
  quick) if declare -F stack_quick >/dev/null; then stack_quick; else echo "no stack_quick"; fi ;;
  audit)
    status=0
    for eco in "${ECOSYSTEMS[@]}"; do
      if ! declare -F "${eco}_audit" >/dev/null; then
        echo "::error::ci/stack.sh declares the ecosystem $eco but has no ${eco}_audit: an ecosystem without an audit is never green (AES 05 §14)."
        status=1; continue
      fi
      mapfile -t files < <(files_of "$eco")
      (( ${#files[@]} )) || { echo "== $eco: no files of it in the repository"; continue; }
      "${eco}_audit" "${files[@]}" || status=1
    done
    exit $status ;;
  declared) echo "ecosystems: ${ECOSYSTEMS[*]}"; echo "languages: ${LANGUAGES[*]}" ;;
  tools) printf '%s\n' "${TOOLS[@]}" ;;
  functions) declare -F | awk '{ print $3 }' ;;
  *) sed -n '2,24p' "$0" >&2; exit 2 ;;
esac
