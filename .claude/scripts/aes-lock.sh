#!/usr/bin/env bash
# AES — A lock shared by every worktree of the project (standard/04 §5).
#
# Roles running in parallel each have their own worktree, but the machine has one set of ports: two
# acceptance runs or two manual tests at the same time would collide on them (the second one fails
# with "port taken", a false FAIL). The commands that start the project's servers run inside the
# "servers" lock: the model works in parallel and only those commands wait for their turn.
#
# Usage:
#   aes-lock.sh <name> -- <command> [args…]   waits for the lock, runs the command and releases it
#   aes-lock.sh status [<name>]               who holds it
#   aes-lock.sh held <name>                   the same, only if whoever holds it is still there (1 if not)
#
# The lock is a folder in the main checkout's .aes/locks/ (atomic mkdir, portable to Git Bash and
# macOS). A lock whose process no longer exists, or older than AES_LOCK_STALE seconds, is released.
# Codex's sandbox shares the machine's ports but not its process numbers: from inside, every process outside looks dead,
# and the other way round (2.26.1). So a lock says the place it was born in and beats every 5 seconds. In the same place
# its process decides; from another one, it is abandoned only when it stops beating while somebody watches.
#   AES_LOCK_WAIT    maximum wait in seconds (1800 by default); then it fails with code 75
#   AES_LOCK_STALE   age at which a lock is considered abandoned (3600 by default)
#   AES_LOCK_POLL    seconds between two looks at a taken lock (3 by default)
# It fails with code 73, at once, where the locks' folder cannot be written.
#
# "servers" has slots and ports of its own (2.7.1). The ports were the reason for taking turns, and a
# private machine has thousands: each slot gets free ports, exported as AES_PORT_<default port> (for
# AES_PORTS="5080 5173": AES_PORT_5080, AES_PORT_5173); slot 1 keeps the default ones. What starts a
# server reads them, with the default as the fallback. What remains is the machine itself (builds,
# browsers): AES_SERVER_SLOTS runs at once, 2 by default.
#   It turns itself on: only when the project's acceptance tests read AES_PORT_ (tests/acceptance/);
#   a project whose tests use fixed ports keeps one slot, as before.
#   AES_SERVER_SLOTS   runs with servers at once (2 when the tests read AES_PORT_, otherwise 1)
set -uo pipefail

root=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
dir="$root/.aes/locks"

name="${1:-}"; shift || true
if [[ "$name" == status ]]; then
  for d in "$dir"/${1:-*}; do [[ -f "$d/owner" ]] && printf '%s: %s\n' "$(basename "$d")" "$(cat "$d/owner")"; done
  exit 0
fi
# Where a process number means something: this PID namespace. Its number is given again to a later sandbox, so the start
# of its first process goes with it. A macOS sandbox does not say what runs outside: each run is a place of its own.
if here=$(readlink /proc/self/ns/pid 2>/dev/null); then here="${here//[^0-9]/}-$(sed 's/.*) //' /proc/1/stat 2>/dev/null | cut -d' ' -f20)"
elif [[ -n "${CODEX_SANDBOX:-}" ]]; then here="sandbox-$$-$(date +%s)"
else here=$(uname -s); fi
field() { sed -nE "s/^(.* )?$2=([^ ]+).*/\2/p" "$1/owner" 2>/dev/null; }
same_place() { local p; p=$(field "$1" place); [[ -z "$p" || "$p" == "$here" ]]; }   # none: a lock from before 2.26.1
if [[ "$name" == held ]]; then
  d="$dir/${1:?Usage: aes-lock.sh held <name>}"; [[ -f "$d/owner" ]] || exit 1
  if same_place "$d"; then kill -0 "$(field "$d" pid)" 2>/dev/null || exit 1
  else [[ -n "$(find "$d/beat" -mmin -1 2>/dev/null)" ]] || exit 1; fi
  cat "$d/owner"; exit
fi
[[ -n "$name" && "${1:-}" == -- ]] || { echo "Usage: aes-lock.sh <name> -- <command> [args...]" >&2; exit 2; }
shift
[[ $# -gt 0 ]] || { echo "The command to run after -- is missing" >&2; exit 2; }

# Inside a lock already held by this process tree (with-servers.sh called from a locked run): no wait.
var="AES_LOCK_HELD_${name//[^A-Za-z0-9]/_}"
if [[ "${!var:-}" == 1 ]]; then "$@"; exit $?; fi

mkdir -p "$dir" 2>/dev/null
if ! w=$(mktemp "$dir/.w.XXXXXX" 2>/dev/null) || ! rm -f "$w"; then
  echo "AES lock: $dir cannot be written from here, so '$name' cannot be taken. A role in Codex gets it from .claude/scripts/aes-codex.sh; in another sandbox, whoever delegated runs this command outside it." >&2; exit 73
fi
poll=${AES_LOCK_POLL:-3}
wait_max=${AES_LOCK_WAIT:-1800}; stale=${AES_LOCK_STALE:-3600}
branch=$(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo '?')

# The slots of "servers" (2.7.1): the project's AES_PORTS and AES_SERVER_SLOTS, from this worktree.
slots=1; default_ports=""
if [[ "$name" == servers ]]; then
  wt=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
  conf() { [[ -n "${!1:-}" ]] && { printf '%s' "${!1}"; return; }; sed -nE "s/^$1=\"?([^\"]*)\"?.*/\1/p" "$wt/.claude/aes.env" 2>/dev/null | tr -d '\r' | head -n1; }
  default_ports=$(conf AES_PORTS)
  if [[ -n "$default_ports" ]] && grep -rqsE 'AES_PORT_[0-9]' "$wt/tests/acceptance" --include='*.ts' --include='*.js' --include='*.mjs' --include='*.cjs' 2>/dev/null; then
    slots=$(conf AES_SERVER_SLOTS); slots=${slots:-2}
  fi
  [[ "$slots" =~ ^[1-9][0-9]*$ ]] || slots=1
fi
slot_dir() { if (( $1 == 1 )); then printf '%s' "$dir/$name"; else printf '%s' "$dir/$name-$1"; fi; }
seen=(); still=()   # by slot: the last beat seen, and how many looks it has not changed for
abandoned() {  # abandoned <slot> <lock folder>: whoever held it is gone, or it is older than AES_LOCK_STALE
  local pid since beat
  pid=$(field "$2" pid); since=$(field "$2" since)
  [[ -n "$since" ]] && (( $(date +%s) - since > stale )) && return 0
  if same_place "$2"; then [[ -n "$pid" ]] && ! kill -0 "$pid" 2>/dev/null; return; fi
  # Looks, not seconds: a machine that wakes up finds every beat old. 15 looks are 45 seconds, nine beats.
  beat="$pid $since $(cat "$2/beat" 2>/dev/null)"
  if [[ "${seen[$1]:-}" == "$beat" ]]; then still[$1]=$((still[$1] + 1)); else seen[$1]=$beat; still[$1]=0; fi
  (( still[$1] >= 15 ))
}

start=$(date +%s); told=0; lock=""; slot=0
while [[ -z "$lock" ]]; do
  for ((i = 1; i <= slots; i++)); do
    d=$(slot_dir "$i")
    if mkdir "$d" 2>/dev/null; then lock=$d; slot=$i; break; fi
    if abandoned "$i" "$d"; then
      echo "AES lock: releasing an abandoned '$(basename "$d")' lock ($(cat "$d/owner" 2>/dev/null))." >&2
      rm -rf "$d" || { echo "AES lock: it cannot be removed from here: $d" >&2; exit 73; }
      ((i--)); continue
    fi
  done
  [[ -n "$lock" ]] && break
  if (( told == 0 )); then
    echo "AES lock: waiting for '$name' ($slots slot(s)), held by $(cat "$(slot_dir 1)/owner" 2>/dev/null || echo '?')…" >&2; told=1
  fi
  (( $(date +%s) - start < wait_max )) || { echo "AES lock: '$name' still held after ${wait_max}s." >&2; exit 75; }
  sleep "$poll"
done
printf 'pid=%s branch=%s since=%s place=%s\n' "$$" "$branch" "$(date +%s)" "$here" > "$lock/owner"
# With no output of its own: whoever reads this command's would wait for it. It ends with this process, killed or not.
( n=0; while kill -0 "$$" 2>/dev/null; do n=$((n + 1)); echo "$n" > "$lock/beat" || break; sleep 5; done ) </dev/null >/dev/null 2>&1 &
beats=$!
trap '{ kill "$beats"; wait "$beats"; } 2>/dev/null; rm -rf "$lock"' EXIT
trap 'exit 130' INT TERM

# The ports of this slot: slot 1 keeps the defaults; the others look for free ones, not taken
# by another slot (each slot lists its ports in its folder).
if [[ "$name" == servers && -n "$default_ports" ]]; then
  # Below the range the system gives to outgoing connections (32768 on Linux, 49152 on the others): a port asked to it
  # with 0 is free now and can be somebody's connection when the server starts (EADDRINUSE, 2.26.0).
  free_port() {
    local port; port=$((20000 + (RANDOM * 32768 + RANDOM) % 12000))
    node -e 'const s=require("net").createServer();s.on("error",()=>process.exit(3));s.listen(+process.argv[1],"127.0.0.1",()=>{console.log(process.argv[1]);s.close()})' "$port" 2>/dev/null \
      || python3 -c 'import socket,sys;s=socket.socket();s.bind(("127.0.0.1",int(sys.argv[1])));print(sys.argv[1]);s.close()' "$port" 2>/dev/null
  }
  for p in $default_ports; do
    port=$p
    if (( slot > 1 )); then
      for _ in 1 2 3 4 5 6 7 8 9 10; do
        port=$(free_port) || port=""
        [[ -n "$port" ]] && ! cat "$dir/$name"*/ports 2>/dev/null | grep -qx "$port" && break
        port=""
      done
      [[ -n "$port" ]] || { echo "AES lock: no free port could be found (node or python3 is needed)." >&2; exit 2; }
    fi
    echo "$port" >> "$lock/ports"
    export "AES_PORT_$p=$port"
  done
  export AES_SERVER_SLOT=$slot
  (( slot > 1 )) && echo "AES lock: '$name' slot $slot, ports: $(for p in $default_ports; do v="AES_PORT_$p"; printf '%s→%s ' "$p" "${!v}"; done)" >&2
fi

export "$var=1"
"$@"
