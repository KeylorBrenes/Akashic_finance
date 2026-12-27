#!/usr/bin/env bash
# AES — Runs verification commands (standard/05 §12), layer L3.
#
# A verification command is a versioned bash script in specs/<ID>/<name>.verify that
# exits with 0 if the criterion is met. It is treated as a protected test.
#
# Usage: run-verify.sh red|green <ref> <path.verify>...
#   green  each command must PASS. The copy from <ref> (the protected base) is run.
#   <ref> "." (2.18.1): the files as they are in the working tree, committed or not. That is what QA and the
#          orchestrator check before committing QA's work; with HEAD, an uncommitted .verify "did not exist"
#          and QA ended BLOCKED (Akashic_finance FL-BUG-002-1). CI always passes a real ref.
#   red    each command must FAIL against the current code (RED). The copy from <ref>
#          (the branch that proposes it) is run. A command that declares "# aes: no-red <reason>" in its
#          first 5 lines is exempt, and the reason is printed for human review.
#
# Variables: AES_VERIFY_TIMEOUT (seconds per command, 300 by default); AES_VERIFY_WARN (60): a command that takes
#   longer is flagged (2.18.1). At close it joins the regression, which every PR pays (Akashic_finance BUG-003 and
#   BUG-004: their first .verify built the release image).
# Each command runs from the repo's root, with the current branch's code.
set -uo pipefail

mode="${1:-}"; ref="${2:-}"; shift 2 || true
case "$mode" in red|green) ;; *) echo "Usage: run-verify.sh red|green <ref> <path.verify>..." >&2; exit 2 ;; esac
[[ $# -gt 0 ]] || { echo "AES verify: no verification commands to run."; exit 0; }

root=$(git rev-parse --show-toplevel); cd "$root" || exit 2
# Locally, inside the servers lock (04 §5): verification commands usually start the project's servers,
# and other roles may be running in parallel (aes-todo FL-017). In CI there is one job per machine.
if [[ -z "${CI:-}" && "${AES_LOCK_HELD_servers:-}" != 1 && -f .claude/scripts/aes-lock.sh ]]; then
  exec bash .claude/scripts/aes-lock.sh servers -- bash "$0" "$mode" "$ref" "$@"
fi
timeout_s="${AES_VERIFY_TIMEOUT:-300}"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
fail=0
# The same output here and in CI (Akashic_salud FL-EN-005-1: a check that read cargo's output passed on the machine and
# failed in CI, whose CARGO_TERM_COLOR=always put colour codes in the text it looked for).
unset FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never

for path in "$@"; do
  copy="$tmp/$(tr '/' '_' <<< "$path")"
  if [[ "$ref" == . ]]; then
    cp "$path" "$copy" 2>/dev/null || { echo "FAIL [verify] $path does not exist in the working tree."; fail=1; continue; }
  elif ! git show "$ref:$path" > "$copy" 2>/dev/null; then
    echo "FAIL [verify] $path does not exist in $ref."; fail=1; continue
  fi
  expected=$(head -n 5 "$copy" | sed -n 's/^# aes: expected-red //p')
  if [[ "$path" == *.adversarial.verify ]]; then
    if [[ ! "$expected" =~ ^[A-Za-z0-9_.-]+$ ]] || grep -Eq '^#[[:space:]]*aes:[[:space:]]*no-red' "$copy"; then
      echo "FAIL [verify] $path requires exactly one expected-red ID and cannot skip RED."
      fail=1; continue
    fi
  fi
  if [[ "$mode" == "red" ]]; then
    reason=$(head -n 5 "$copy" | sed -n 's/^#[[:space:]]*aes:[[:space:]]*no-red[[:space:]]*//p' | head -n1)
    if [[ -n "$reason" ]]; then
      echo "INFO [verify] $path declares no RED: $reason  (requires explicit human approval)"
      continue
    fi
  fi
  echo "── $path ($mode)"
  t0=$(date +%s)
  ctype=${LC_ALL:-${LC_CTYPE:-${LANG:-C}}}
  # Messages in English whatever the machine's language: the check below reads "command not found".
  LC_ALL='' LC_CTYPE="$ctype" LC_MESSAGES=C timeout "$timeout_s" bash "$copy" > "$tmp/out" 2>&1
  status=$?
  secs=$(( $(date +%s) - t0 ))
  if (( secs > ${AES_VERIFY_WARN:-60} )); then
    msg="$path took ${secs} s (more than ${AES_VERIFY_WARN:-60} s): it will run on every PR once its item closes. Check the file that decides the behaviour, or what the running servers answer; a full or image build belongs to the project's own build check."
    if [[ "${GITHUB_ACTIONS:-}" == true ]]; then echo "::warning::$msg"; else echo "WARN [verify] $msg"; fi
  fi
  sed 's/^/   │ /' "$tmp/out" | tail -n 40
  if [[ $status -eq 127 ]] || grep -aiq 'command not found' "$tmp/out"; then
    echo "FAIL [verify] $path: missing command invalidates $mode evidence."; fail=1
  elif [[ "$path" == *.adversarial.verify ]] && {
    if [[ "$mode" == red ]]; then
      [[ $status != 1 || "$(grep '^AES_ASSERT_' "$tmp/out")" != "AES_ASSERT_FAIL $expected" ]]
    else
      [[ "$(grep '^AES_ASSERT_' "$tmp/out")" != "AES_ASSERT_PASS $expected" ]]
    fi
  }; then
    echo "FAIL [verify] $path missing or inconsistent $mode assertion evidence."
    fail=1
  elif [[ "$mode" == "green" && $status -ne 0 ]]; then
    echo "FAIL [verify] $path had to pass and exited with code $status."; fail=1
  elif [[ "$mode" == "red" && $status -eq 0 ]]; then
    echo "FAIL [verify] $path PASSES against the current code: it shows neither the defect nor the absence of the change (RED)."; fail=1
  elif [[ "$mode" == "red" && $status -eq 124 ]]; then
    echo "FAIL [verify] $path exceeded the time limit: a timeout is not RED."; fail=1
  else
    echo "OK   [verify] $path (code $status)"
  fi
done
(( fail == 0 )) && echo "AES verify ($mode): OK"
exit $fail
