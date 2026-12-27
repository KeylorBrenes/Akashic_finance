#!/usr/bin/env bash
# AES — How much the cycle records about itself (2.9.0, standard/09 §1): AES_RECORD in .claude/aes.env.
#
#   full  everything: findings, failures and decisions during the cycle; the retrospective and the metrics at
#         close. While the project and its harness are still learning.
#   lean  by exception: only what went wrong (a FAIL cycle, a BLOCKED, a human intervention, CI over the
#         budget) and the product's decisions. A stable build stops paying for "it went well" notes.
#
# Usage (the human's, from the main checkout on dev; no agent and no model tokens):
#   bash .claude/scripts/aes-record.sh            the mode, the closes since the last failure, and a suggestion
#   bash .claude/scripts/aes-record.sh lean|full  changes it in one go (aes-setting.sh): a PR that the agents' app opens
#        and YOUR gh approves; it merges when CI is green, and this checkout pulls dev.
#
# The suggestion: lean after AES_RECORD_LEAN_AFTER (10) closes in a row with no new failure in
# docs/records/ (or the old docs/agent-failure-log.md); full again when 2 of the last 5 closes added failures. It only suggests.
set -uo pipefail
root=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
cd "$root" || exit 2
env_file=.claude/aes.env
envv() { sed -nE "s/^$1=\"?([^\"]*)\"?.*/\1/p" "$env_file" 2>/dev/null | tail -n1; }
mode=$(envv AES_RECORD); mode=${mode:-full}
after=$(envv AES_RECORD_LEAN_AFTER); after=${after:-10}
base=origin/dev

git fetch -q origin 2>/dev/null || true

# The closes merged into dev, newest first, and whether each one added a failure entry (FL-NNN).
closes() {
  git log "$base" --first-parent --merges --format='%H %s' 2>/dev/null | grep -E 'from [^ ]+/spec/[A-Z]+-[0-9]+-close' \
  | while read -r h _; do
      if git diff "$h^1" "$h" -- docs/agent-failure-log.md docs/records/ 2>/dev/null | grep -E '^\+#+ *FL-[0-9A-Z]' >/dev/null; then echo fail; else echo clean; fi
    done
}

status() {
  local list streak=0 recent_fails n
  mapfile -t list < <(closes)
  for s in "${list[@]}"; do if [[ $s == clean ]]; then streak=$((streak + 1)); else break; fi; done
  recent_fails=$(printf '%s\n' "${list[@]:0:5}" | grep -c fail)
  n=${#list[@]}
  echo "AES_RECORD=$mode · $n close(s) on dev · $streak in a row without a new failure · $recent_fails of the last 5 added failures"
  if [[ $mode == full ]] && (( streak >= after )); then
    echo "Suggestion: lean. $streak closes in a row added no failure: the notes are confirming, not teaching."
    echo "  bash .claude/scripts/aes-record.sh lean"
  elif [[ $mode == lean ]] && (( recent_fails >= 2 )); then
    echo "Suggestion: full. $recent_fails of the last 5 closes added failures: something is changing, and it is worth learning again."
    echo "  bash .claude/scripts/aes-record.sh full"
  else
    echo "No change suggested (lean after $after clean closes in a row, AES_RECORD_LEAN_AFTER)."
  fi
}

set_mode() {
  [[ "$1" == "$mode" ]] && { echo "AES_RECORD is already $1."; return 0; }
  bash .claude/scripts/aes-setting.sh AES_RECORD "$1" aes-record.sh "How much the cycle records about itself (2.9.0): full or lean (bash .claude/scripts/aes-record.sh)."
}

case "${1:-}" in
  ""|status) status ;;
  lean|full) set_mode "$1" ;;
  *) echo "Usage: aes-record.sh [status|lean|full]" >&2; exit 2 ;;
esac
