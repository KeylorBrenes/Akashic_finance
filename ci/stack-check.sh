#!/usr/bin/env bash
# AES — The stack contract: what the repository contains against what its adapter declares (05 §14, 2.5).
#
# A stack that is half adapted fails open: an audit that skips a lockfile it does not know, a validate that
# never compiles the new language. This check fails CLOSED instead, with the exact fix:
#   - an ecosystem or a language present in the repository (ci/ecosystems.tsv) that ci/stack.sh does not
#     declare, nor ci/stack.exempt exempts with a reason        → FAIL
#   - a declared package ecosystem without its <eco>_audit, or no stack_validate or stack_task → FAIL
#   - with --tools: a command of the adapter's TOOLS missing on this machine     → FAIL
# It runs in CI (after the stack's setup) and in aes-doctor.sh. New libraries inside a declared
# ecosystem change nothing: only a new ecosystem or language does, and then the adapter is updated first,
# in a spec/ PR (the aes-stack skill), before the code that brings it.
#
# Usage: bash ci/stack-check.sh [--tools] [--table <tsv>]
#        bash ci/stack-check.sh --deps-re     the ERE of every dependency file AES knows (for the guard)
# ci/stack.exempt (optional, the project's): one line per exemption, "<path ERE><TAB><reason>".
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 2
here=$(cd "$(dirname "$0")" && pwd)
table="$here/ecosystems.tsv"; [[ -f "$table" ]] || table=ci/ecosystems.tsv
tools=0
while (( $# )); do
  case "$1" in
    --tools) tools=1 ;;
    --table) table=$2; shift ;;
    --deps-re) awk -F'\t' '!/^#/ && $2 == "pkg" { printf "%s%s", (n++ ? "|" : ""), $3 }' "$table"; echo; exit 0 ;;
  esac
  shift
done
[[ -f "$table" ]] || { echo "::error::AES stack: $table is missing (it comes with AES: install-aes.sh --upgrade)."; exit 1; }

fail=0
err() { echo "::error::AES stack: $*"; fail=1; }

# AES's own files and vendored content are never the product's stack.
default_exempt='(^|/)node_modules/|^\.claude/|^\.opencode/|^\.opencodereview/|^\.aes/|^\.github/|^ci/|^docs/|^specs/'
exempt_re="$default_exempt"
if [[ -f ci/stack.exempt ]]; then
  while IFS=$'\t' read -r re reason; do
    [[ -z "$re" || "$re" == \#* ]] && continue
    [[ -n "${reason// /}" ]] || { err "ci/stack.exempt: '$re' has no reason (one is required, after a tab)."; continue; }
    exempt_re+="|$re"
  done < <(tr -d '\r' < ci/stack.exempt)
fi
mapfile -t files < <(git ls-files | grep -vE "$exempt_re" || true)

# The adapter's declaration.
if [[ ! -f ci/stack.sh ]]; then
  err "ci/stack.sh is missing: the project has no stack adapter. Write it with the aes-stack skill."
  exit 1
fi
decl=$(bash ci/stack.sh declared 2>/dev/null) || { err "bash ci/stack.sh declared failed."; exit 1; }
read -r -a ecos <<< "$(sed -n 's/^ecosystems: *//p' <<< "$decl")"
read -r -a langs <<< "$(sed -n 's/^languages: *//p' <<< "$decl")"
funcs=$(bash ci/stack.sh functions 2>/dev/null)
declared=" ${ecos[*]:-} ${langs[*]:-} "

# What the repository contains.
present=()
while IFS=$'\t' read -r id kind re; do
  [[ -z "$id" || "$id" == \#* || "$id" == id ]] && continue
  example=$(printf '%s\n' "${files[@]}" | grep -E "$re" | head -n1 || true)
  [[ -n "$example" ]] || continue
  present+=("$id")
  if [[ "$declared" != *" $id "* ]]; then
    what=$([[ "$kind" == pkg ]] && echo "the package ecosystem" || echo "the language")
    err "the repository uses $what '$id' (e.g. $example), and ci/stack.sh does not declare it. Update the adapter first, in a spec/ PR (aes-stack skill): add '$id' to $([[ "$kind" == pkg ]] && echo ECOSYSTEMS || echo LANGUAGES)$([[ "$kind" == pkg ]] && echo " with its ${id}_audit"), make stack_validate cover it and install it in .github/actions/aes-stack; or exempt the path with a reason in ci/stack.exempt."
  fi
done < <(tr -d '\r' < "$table")

# The declaration's own contract.
grep -qx stack_validate <<< "$funcs" || err "ci/stack.sh has no stack_validate."
grep -qx stack_task <<< "$funcs" || err "ci/stack.sh has no stack_task: the tests a task's change can break, which the role's gate runs before it ends (2.25.0). Add it in a spec/ PR (aes-stack skill, 'stack_task')."
for e in "${ecos[@]}"; do
  grep -qx "${e}_audit" <<< "$funcs" || err "ci/stack.sh declares the ecosystem '$e' without ${e}_audit: an ecosystem without an audit is never green."
  awk -F'\t' -v id="$e" '$1 == id && $2 == "pkg" { ok = 1 } END { exit !ok }' "$table" \
    || err "ci/stack.sh declares '$e', which is not a package ecosystem of $table (a typo, or a new one: add it to the table with its files)."
done
for x in "${ecos[@]}" "${langs[@]}"; do
  [[ -z "$x" ]] && continue
  [[ " ${present[*]:-} " == *" $x "* ]] || echo "::notice::AES stack: '$x' is declared but nothing of it is in the repository yet (fine if it is about to arrive)."
done

if (( tools )); then
  while IFS= read -r t; do
    [[ -z "$t" ]] && continue
    command -v "$t" >/dev/null 2>&1 || err "the tool '$t' (TOOLS in ci/stack.sh) is not installed. In CI, install it in .github/actions/aes-stack; here, on this machine."
  done < <(bash ci/stack.sh tools 2>/dev/null)
fi

if (( fail == 0 )); then
  echo "AES stack: OK — ecosystems: ${ecos[*]:-none}; languages: ${langs[*]:-none}."
fi
exit $fail
