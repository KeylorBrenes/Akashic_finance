#!/usr/bin/env bash
# AES — Semgrep (static security analysis, standard/05 §7) at a fixed version, the same for every role.
#
# In aes-todo the local SAST depended on who ran the task (FL-012): OpenCode's programmer could not run
# semgrep, the one on Claude installed it on its own. This script installs the fixed version once in
# this machine's AES cache (a Python virtual environment per platform, aes-machine.sh; 2.21.0: before, the
# project's .aes/tools/, which a disk shared by Windows and Linux mixed up) and runs it the same way for all;
# aes-doctor.sh installs it, so no role needs to.
#
# Usage:
#   aes-semgrep.sh install          installs AES_SEMGREP_VERSION once per machine and platform (Python 3 and pip)
#   aes-semgrep.sh version
#   aes-semgrep.sh scan [<base>]    the task's scan, as in CI: only findings new relative to <base>
#                                   (aes-base.sh by default), rules AES_SAST_CONFIG (p/owasp-top-ten).
#                                   Exit 1 if there is an ERROR finding
#   aes-semgrep.sh -- <args…>       any other semgrep command
#
# Always with --metrics=off and the version check off. The rules are downloaded from the Semgrep
# registry (that is its only network call).
set -euo pipefail

root=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
# shellcheck disable=SC1091
[[ -f "$root/.claude/aes.env" ]] && source "$root/.claude/aes.env"
: "${AES_SEMGREP_VERSION:=1.187.0}"
: "${AES_SAST_CONFIG:=p/owasp-top-ten}"
# shellcheck disable=SC1091  # aes-machine.sh, next to this script
source "$(dirname "$0")/aes-machine.sh"
venv="$(aes_tools_dir)/semgrep-$AES_SEMGREP_VERSION"
export SEMGREP_ENABLE_VERSION_CHECK=0 SEMGREP_SEND_METRICS=off

# Semgrep writes its settings and its log in ~/.semgrep on every run, and stops if it cannot. Codex's sandbox gives the
# home read-only, and four finished tasks of Akashic_salud ended BLOCKED for it (2.26.1). There, both go to a temporary
# folder that starts from this user's settings. It is tried by writing: a sandbox can say yes to a mere question.
writable() { local f; mkdir -p "$1" 2>/dev/null && f=$(mktemp "$1/aes.XXXXXX" 2>/dev/null) && rm -f "$f"; }
own=${XDG_CONFIG_HOME:-}; [[ -n "$own" && -d "$own" ]] || own=$HOME
own+=/.semgrep
if ! writable "$own"; then
  scratch=$(mktemp -d); trap 'rm -rf "$scratch"' EXIT
  if [[ -r "$own/settings.yml" ]]; then cp "$own/settings.yml" "$scratch/"; chmod 600 "$scratch/settings.yml"; fi
  export SEMGREP_SETTINGS_FILE=${SEMGREP_SETTINGS_FILE:-$scratch/settings.yml} SEMGREP_LOG_FILE=${SEMGREP_LOG_FILE:-$scratch/semgrep.log}
fi

bin() {
  local b
  for b in "$venv/bin/semgrep" "$venv/Scripts/semgrep.exe" "$venv/Scripts/semgrep"; do
    [[ -x "$b" || -f "$b" ]] && { printf '%s' "$b"; return 0; }
  done
  return 1
}
install() {
  bin >/dev/null && return 0
  local py=""
  for c in python3 python "py -3"; do
    if $c -c 'import sys; sys.exit(0 if sys.version_info >= (3, 9) else 1)' 2>/dev/null; then py=$c; break; fi
  done
  [[ -n "$py" ]] || { echo "AES semgrep: Python 3.9 or newer is missing from the PATH." >&2; return 1; }
  echo "AES semgrep: installing semgrep $AES_SEMGREP_VERSION in $venv (once)…" >&2
  mkdir -p "$(dirname "$venv")"
  $py -m venv "$venv" >&2
  local pip="$venv/bin/pip"; [[ -f "$pip" ]] || pip="$venv/Scripts/pip.exe"
  "$pip" install --quiet --disable-pip-version-check "semgrep==$AES_SEMGREP_VERSION" >&2
  bin >/dev/null || { echo "AES semgrep: the installation left no semgrep in $venv." >&2; return 1; }
}
run() { install && "$(bin)" "$@"; }

cmd="${1:-}"; shift || true
case "$cmd" in
  install) install; bin; echo ;;
  version) run --version ;;
  --) run "$@" ;;
  scan)
    base="${1:-$(bash "$(dirname "$0")/aes-base.sh")}"
    mb=$(git merge-base "$base" HEAD)
    echo "AES semgrep: new findings relative to $base (rules $AES_SAST_CONFIG)." >&2
    run scan --config "$AES_SAST_CONFIG" --baseline-commit "$mb" --metrics=off --severity WARNING --severity INFO || true
    run scan --config "$AES_SAST_CONFIG" --baseline-commit "$mb" --metrics=off --severity ERROR --error
    ;;
  *) sed -n '2,19p' "$0" >&2; exit 2 ;;
esac
