#!/usr/bin/env bash
# AES — The periodic audit of the whole product (2.19.0, standard/05 §15).
#
# Every review in the cycle (the guard, Semgrep, the second review, the verifier) looks at one task's diff.
# What only shows when stories pile up goes unseen:
#   - the architecture drifting;
#   - the same thing solved twice;
#   - a weakness spread over files;
#   - slow paths;
#   - dead code.
# The audit looks at the product as it stands. It runs before every release, and every AES_AUDIT_EVERY closed
# items if the project wants it more often (0 = only before a release).
#   1. This script is the deterministic pass, over the whole repository at HEAD. It runs:
#      - Semgrep with the project's rules (AES_SAST_CONFIG) on every file, not only new findings;
#      - the dependency audit of every declared ecosystem;
#      - duplication (jscpd, a fixed version);
#      - size per folder;
#      - the adapter's stack_audit, if ci/stack.sh defines one (the stack's own checks: layer rules,
#        unused dependencies or exports, …).
#      The outputs go to .aes/audit/<name>/, and numbers.md sums them up.
#   2. The auditor role (.claude/agents/auditor.md, read-only) reads them with the code, the ADRs and the
#      catalogue, and returns findings with evidence and severity.
#   3. The orchestrator writes docs/audits/<name>.md, puts the findings in the backlog (BUG with severity /
#      CH) and the [aes] ones in the record; a Critical one stops the release (aes-cycle references/audit.md).
#
# Usage:
#   aes-audit.sh run <name>     the deterministic pass (name: REL-002, or AU-<date> for an audit between releases)
#   aes-audit.sh due            "due" if AES_AUDIT_EVERY items closed since the last audit (exit 0), else exit 1
# Variables: AES_AUDIT_EVERY (0), AES_JSCPD_VERSION (4.0.5), AES_AUDIT_PATHS (the folders to measure; by
#   default every tracked folder except tests, docs, specs and the AES ones).
set -uo pipefail
root=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
# shellcheck disable=SC1091
[[ -f "$root/.claude/aes.env" ]] && source "$root/.claude/aes.env"
: "${AES_AUDIT_EVERY:=0}" "${AES_JSCPD_VERSION:=4.0.5}" "${AES_SAST_CONFIG:=p/owasp-top-ten}"

last_audit() { git log -1 --format=%H -- docs/audits/ 2>/dev/null; }

case "${1:-}" in
  due)
    (( AES_AUDIT_EVERY > 0 )) || { echo "AES_AUDIT_EVERY=0: the audit runs before each release only."; exit 1; }
    since=$(last_audit); range=${since:+$since..HEAD}
    n=$(git log --first-parent --format=%s "${range:-HEAD}" | grep -cE '^(docs\([A-Z]+-[0-9]+\): close|Merge pull request #[0-9]+ from [^ ]+/spec/[A-Z]+-[0-9]+-close)' || true)
    if (( n >= AES_AUDIT_EVERY )); then echo "due: $n items closed since the last audit (AES_AUDIT_EVERY=$AES_AUDIT_EVERY)"; exit 0; fi
    echo "not due: $n of $AES_AUDIT_EVERY items closed since the last audit"; exit 1 ;;
  run) name=${2:?usage: aes-audit.sh run <name>} ;;
  *) sed -n '2,/^set -uo/p' "$0" | sed '$d'; exit 2 ;;
esac

out="$root/.aes/audit/$name"; mkdir -p "$out"
cd "$(git rev-parse --show-toplevel)" || exit 2
head=$(git rev-parse --short HEAD)
paths=${AES_AUDIT_PATHS:-$(git ls-files | awk -F/ 'NF > 1 { print $1 }' | sort -u \
  | grep -vE '^\.' | grep -vxE 'tests?|docs|specs|spikes|ci|node_modules' | paste -sd' ')}
echo "AES audit $name on $head — measured folders: ${paths:-the whole repository}"

# 1. Semgrep over every file (not only what is new): every finding counts, with its severity.
sem="(not run)"
if bash .claude/scripts/aes-semgrep.sh install >/dev/null 2>&1; then
  # shellcheck disable=SC2086
  bash .claude/scripts/aes-semgrep.sh -- scan --config "$AES_SAST_CONFIG" --metrics=off --json --output "$out/semgrep.json" ${paths:-.} >/dev/null 2>"$out/semgrep.log" || true
  if [[ -s "$out/semgrep.json" ]]; then
    sem=$(node -e 'const r=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).results||[];const c={};for(const x of r){const s=x.extra?.severity||"?";c[s]=(c[s]||0)+1}console.log(Object.entries(c).map(([k,v])=>k+" "+v).join(", ")||"none")' "$out/semgrep.json")
  fi
fi

# 2. The dependency audit, every ecosystem (not only when a PR changes them).
if bash ci/audit.sh >"$out/deps.log" 2>&1; then deps="no known vulnerabilities"; else deps="FINDINGS (deps.log)"; fi

# 3. Duplication: blocks of 10+ lines repeated, as a percentage of the measured code.
dup="(not run)"
if command -v npx >/dev/null && [[ -n $paths ]]; then
  # shellcheck disable=SC2086
  npx --yes "jscpd@$AES_JSCPD_VERSION" --silent --min-lines 10 --reporters json --output "$out/jscpd" \
    --ignore '**/node_modules/**,**/target/**,**/dist/**,**/bin/**,**/obj/**,**/*.lock,**/package-lock.json' $paths >/dev/null 2>"$out/jscpd.log" || true
  if [[ -s "$out/jscpd/jscpd-report.json" ]]; then
    # shellcheck disable=SC2016  # JavaScript template literals, not shell
    dup=$(node -e 'const t=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).statistics?.total||{};console.log(`${(t.percentage??0)}% (${t.clones??0} clones, ${t.duplicatedLines??0} of ${t.lines??0} lines)`)' "$out/jscpd/jscpd-report.json")
  fi
fi

# 4. Size per folder (tracked lines), to see where the product grows.
{ for p in $paths; do printf '%s\t%s\n' "$p" "$(git ls-files -- "$p" | xargs -r cat 2>/dev/null | wc -l | tr -d ' ')"; done; } > "$out/size.tsv"

# 5. The stack's own audit, if the adapter defines one (layer rules, unused dependencies/exports…).
stack="(the adapter has no stack_audit)"
if grep -qE '^[[:space:]]*stack_audit[[:space:]]*\(\)' ci/stack.sh 2>/dev/null; then
  if bash -c 'source ci/stack.sh >/dev/null 2>&1 || true; stack_audit' >"$out/stack.log" 2>&1; then stack="OK (stack.log)"; else stack="FINDINGS (stack.log)"; fi
fi

prev=$(find docs/audits -maxdepth 1 -name "*.md" 2>/dev/null | sort | tail -n1)
{
  echo "# Audit $name — deterministic pass ($head, $(date -u +%Y-%m-%d))"
  echo
  echo "| Measure | Now | Raw output |"
  echo "|---|---|---|"
  echo "| Semgrep ($AES_SAST_CONFIG), whole repository | $sem | semgrep.json |"
  echo "| Dependency audit | $deps | deps.log |"
  echo "| Duplication (jscpd, 10+ lines) | $dup | jscpd/ |"
  echo "| The stack's audit | $stack | stack.log |"
  echo
  echo "Size (tracked lines): $(awk -F'\t' '{ printf "%s%s %s", (NR > 1 ? ", " : ""), $1, $2 }' "$out/size.tsv")"
  echo
  echo "Previous audit: ${prev:-none (first audit)}"
} > "$out/numbers.md"
cat "$out/numbers.md"
echo
echo "Next: the auditor with A1 (aes-cycle references/audit.md), on this same commit."
