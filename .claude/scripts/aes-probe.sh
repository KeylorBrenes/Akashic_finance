#!/usr/bin/env bash
# AES — One check of the manual test, as one short command (2.7.2, standard/05 §8).
# Against the servers that aes-servers.sh keeps running for this worktree (their ports, their database).
#
# The API: one request per command; the response's status line, headers and body are the evidence.
#   bash .claude/scripts/aes-probe.sh GET /api/tasks
#   bash .claude/scripts/aes-probe.sh POST /api/tasks --json '{"title":"Comprar pan"}'
#   bash .claude/scripts/aes-probe.sh --as ana POST /api/session --json '{"username":"ana","password":"prueba-123"}'
#   bash .claude/scripts/aes-probe.sh --as ana GET /api/tasks        (the cookies of "ana" travel with it)
#   options: --as <name> (a cookie jar per user), --json <body>, --header 'K: V' (repeatable), --raw
#
# The interface: a browser at the run's web address, with steps as words (no script to write):
#   bash .claude/scripts/aes-probe.sh ui --width 360 goto /login fill "Usuario" ana fill "Contraseña" prueba-123 \
#     click "Entrar" expect "Tus tareas" shot inicio
#   steps: goto <path> · fill <label> <value> · click <button, link or text> · press <key> · select <label> <option>
#          expect <text> · absent <text> · wait <ms> · shot <name> (a PNG outside the repo; its path is printed)
#   The browser is the acceptance tests' Playwright (tests/acceptance/node_modules).
#   A desktop app (2.14.0, 05 §11): AES_UI_DRIVER in .claude/aes.env names the project's driver (a command
#   that takes the same steps, `goto` being a screen or a route of the app); aes-probe.sh ui runs it instead.
#
# Test data: plainly fake (ana, prueba-123), different from the tests'. If the environment refuses a
# command, the result is BLOCKED with that reason: a check is never reworded to get around a control.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
wt=$(git rev-parse --show-toplevel)
main=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
# A desktop app's driver (2.14.0): it starts and drives the built app itself, in this worktree, with or
# without the servers (their addresses go in the environment when they are running).
drv=$(sed -nE 's/^AES_UI_DRIVER="?([^"]*)"?.*/\1/p' "$main/.claude/aes.env" 2>/dev/null | tail -n1)
key=$(printf '%s' "$wt" | cksum | cut -d' ' -f1)
if [[ "${1:-}" == ui && -n "$drv" ]]; then
  shift
  if [[ -f "$main/.aes/servers/$key.env" ]]; then
    AES_RUN_API=$(sed -nE 's/^API=//p' "$main/.aes/servers/$key.env"); AES_RUN_WEB=$(sed -nE 's/^WEB=//p' "$main/.aes/servers/$key.env")
    export AES_RUN_API AES_RUN_WEB
  fi
  read -r -a drv_cmd <<< "$drv"
  cd "$wt" && exec "${drv_cmd[@]}" "$@"
fi
state="$main/.aes/servers/$key.env"
[[ -f "$state" ]] || { echo "aes-probe: no servers for this worktree. First: bash .claude/scripts/aes-servers.sh start [--web]" >&2; exit 3; }
api=$(sed -nE 's/^API=//p' "$state"); web=$(sed -nE 's/^WEB=//p' "$state")

if [[ "${1:-}" == ui ]]; then
  shift
  [[ -n "$web" ]] || web=$api
  # Git Bash turns an argument like "/login" into "C:/Program Files/Git/login" before a Windows program
  # sees it (aes-todo US-005, 2.9.2). The steps go through untouched, and the two paths are converted here.
  if command -v cygpath >/dev/null 2>&1; then here=$(cygpath -m "$here"); wt=$(cygpath -m "$wt"); fi
  MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' exec node "$here/aes-ui.mjs" "$wt" "$web" "$@"
fi

as=""; json=""; raw=0; headers=()
while [[ "${1:-}" == --* ]]; do
  case "$1" in
    --as) as=$2; shift 2 ;;
    --json) json=$2; shift 2 ;;
    --header) headers+=(-H "$2"); shift 2 ;;
    --raw) raw=1; shift ;;
    *) echo "aes-probe: unknown option $1" >&2; exit 2 ;;
  esac
done
method=${1:?Usage: aes-probe.sh [--as <name>] <METHOD> <path> [--json <body>]}; path=${2:?the path is missing}
shift 2
while [[ "${1:-}" == --* ]]; do
  case "$1" in
    --json) json=$2; shift 2 ;;
    --header) headers+=(-H "$2"); shift 2 ;;
    --as) as=$2; shift 2 ;;
    --raw) raw=1; shift ;;
    *) echo "aes-probe: unknown option $1" >&2; exit 2 ;;
  esac
done
args=(-sS -i -X "$method" "${headers[@]}" --max-time 30)
if [[ -n "$as" ]]; then jar="$main/.aes/servers/$key.cookies-${as//[^A-Za-z0-9_-]/_}"; args+=(-b "$jar" -c "$jar"); fi
[[ -n "$json" ]] && args+=(-H 'Content-Type: application/json' --data-binary "$json")
echo "> $method $path${as:+ (as $as)}${json:+ $json}"
out=$(curl "${args[@]}" "$api$path" 2>&1); rc=$?
if (( raw )); then printf '%s\n' "$out"; else printf '%s\n' "$out" | head -c 6000; echo; fi
exit $rc
