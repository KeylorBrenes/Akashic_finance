#!/usr/bin/env bash
# AES — The project's servers for a manual test, kept running between commands (2.7.2, standard/05 §8).
#
# The verifier's manual test used to be one script run inside with-servers.sh, written to $TEMP by a
# role that has no Write tool: a long heredoc that the environment's command check could not verify, so
# it was refused (aes-todo US-004/TASK-001: no manual test, no PASS). Now the servers stay up and each
# check is one short command of aes-probe.sh:
#
#   bash .claude/scripts/aes-servers.sh start [--web]   starts them (with-servers.sh: own database, own ports)
#   bash .claude/scripts/aes-probe.sh GET /api/health   … as many short checks as needed
#   bash .claude/scripts/aes-servers.sh stop            stops them, always, before the report
#   bash .claude/scripts/aes-servers.sh status          what is running, and where
#
# They belong to this worktree: two roles in two worktrees each have their own (the "servers" lock gives
# each its ports, aes-lock.sh). They stop by themselves after AES_SERVERS_TTL seconds (1800 by default).
# For the verifier and the orchestrator's demo; the programmer and QA do not use them (bash-guard.sh).
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)
wt=$(git rev-parse --show-toplevel)
main=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
key=$(printf '%s' "$wt" | cksum | cut -d' ' -f1)
dir="$main/.aes/servers"; state="$dir/$key.env"; stopf="$dir/$key.stop"; log="$dir/$key.log"
mkdir -p "$dir"

alive() { [[ -f "$state" ]] && kill -0 "$(sed -nE 's/^PID=//p' "$state")" 2>/dev/null; }

case "${1:-}" in
  start)
    shift
    if alive; then echo "aes-servers: already running for this worktree:"; grep -E '^(API|WEB)=' "$state"; exit 0; fi
    rm -f "$state" "$stopf"
    ttl=${AES_SERVERS_TTL:-1800}
    # with-servers.sh holds the lock and the servers; its command writes where they are and waits for stop.
    nohup bash "$here/with-servers.sh" "$@" -- bash "$0" _hold "$state" "$stopf" "$ttl" > "$log" 2>&1 < /dev/null &
    pid=$!
    disown 2>/dev/null || true
    for ((i = 0; i < ${AES_WAIT_SECONDS:-300}; i++)); do
      if [[ -f "$state" ]]; then
        echo "PID=$pid" >> "$state"
        echo "aes-servers: ready (they stop by themselves in ${ttl}s; stop them with: bash .claude/scripts/aes-servers.sh stop)"
        grep -E '^(API|WEB)=' "$state"; exit 0
      fi
      kill -0 "$pid" 2>/dev/null || { echo "aes-servers: they did not start. Last lines:" >&2; tail -n 30 "$log" >&2; exit 4; }
      sleep 1
    done
    echo "aes-servers: not ready after ${AES_WAIT_SECONDS:-300}s. Last lines:" >&2; tail -n 30 "$log" >&2
    touch "$stopf"; exit 4 ;;
  _hold)
    # Inside with-servers.sh (its environment has the run's URLs): publish them and wait.
    st=$2 sf=$3 ttl=$4
    base() { sed -nE 's#^(https?://[^/]+).*#\1#p' <<< "$1"; }
    { echo "API=$(base "${AES_RUN_API_HEALTH:-}")"; [[ -n "${AES_RUN_WEB_URL:-}" ]] && echo "WEB=$(base "$AES_RUN_WEB_URL")"; } > "$st.tmp"
    mv "$st.tmp" "$st"
    end=$(( $(date +%s) + ttl ))
    while [[ ! -f "$sf" ]] && (( $(date +%s) < end )); do sleep 1; done
    rm -f "$sf" "$st"; exit 0 ;;
  stop)
    if ! alive; then rm -f "$state"; echo "aes-servers: nothing running for this worktree."; exit 0; fi
    pid=$(sed -nE 's/^PID=//p' "$state")
    touch "$stopf"
    for ((i = 0; i < 60; i++)); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
    if kill -0 "$pid" 2>/dev/null; then kill "$pid" 2>/dev/null; sleep 2; fi
    rm -f "$state" "$stopf" "$dir/$key".cookies-*
    echo "aes-servers: stopped." ;;
  status)
    if alive; then echo "aes-servers: running for this worktree:"; grep -E '^(API|WEB)=' "$state"; else echo "aes-servers: nothing running for this worktree."; fi ;;
  *)
    sed -n '2,17p' "$0"; exit 2 ;;
esac
