#!/usr/bin/env bash
# AES — functions shared by the hooks. Loaded with: source "$(dirname "$0")/lib.sh"

# Paths no implementation role can touch (used in role-guard.sh).
# shellcheck disable=SC2034
AES_PROTECTED_RE='^(tests/acceptance/|specs/|ci/|\.github/|\.claude/|\.opencode/|\.codex/|\.agents/|\.opencodereview/|docs/ci/|opencode\.json$|AGENTS\.md$|CLAUDE\.md$)'

# Reads the hook's JSON input once.
aes_read_input() { AES_INPUT=$(cat); }
aes_get() { jq -r "$1 // empty" <<< "$AES_INPUT"; }

# Role: empty = main session (orchestrator). Otherwise, the subagent's name, or (2.21.0) AES_ROLE from the
# environment: a role run as its own headless session (aes-claude.sh, `claude -p --agent`), whose hooks may not
# carry agent_type. The orchestrator's session never has AES_ROLE: it cannot change its own hooks' environment.
aes_role() { local r; r=$(aes_get '.agent_type'); printf '%s' "${r:-${AES_ROLE:-}}"; }

# Normalizes a path (Windows or POSIX) to a form with "/" and without "./".
aes_norm() { local p="${1//\\//}"; printf '%s' "${p#./}"; }

# Root of the repository that contains a path (or the hook's cwd).
aes_repo_root() {
  local dir="$1"
  [[ -d "$dir" ]] || dir=$(dirname "$dir")
  while [[ ! -d "$dir" && "$dir" != "." && "$dir" != "/" ]]; do dir=$(dirname "$dir"); done
  git -C "$dir" rev-parse --show-toplevel 2>/dev/null || git rev-parse --show-toplevel 2>/dev/null
}

# The long Windows form of a path (Git Bash): cygpath converts only what exists (a file about to be written does
# not), so the existing part is converted and the rest appended.
aes_win_long() {
  local head=$1 tail=""
  while [[ ! -e "$head" && "$head" == */* ]]; do tail="/${head##*/}$tail"; head=${head%/*}; done
  printf '%s%s' "$(cygpath -m -l "${head:-/}" 2>/dev/null || cygpath -m "${head:-/}")" "$tail"
}

# Turns an absolute path into one relative to the repo's root (case-insensitive comparison,
# because on Windows "h:/" and "H:/" are the same drive). Prints nothing if it is outside the repo.
aes_rel_path() {
  local file root lf lr
  file=$(aes_norm "$1"); root=$(aes_norm "$2")
  # Git Bash may return /h/Projects instead of H:/Projects: unify.
  if [[ "$root" =~ ^/([a-zA-Z])/(.*)$ ]]; then root="${BASH_REMATCH[1]}:/${BASH_REMATCH[2]}"; fi
  if [[ "$file" =~ ^/([a-zA-Z])/(.*)$ ]]; then file="${BASH_REMATCH[1]}:/${BASH_REMATCH[2]}"; fi
  # Any other MSYS path (/tmp/…, /usr/…) and 8.3 short names (RUNNER~1): cygpath gives both the same long
  # Windows form (2.21.0: a path outside that form looked outside the repo, and was let through).
  if command -v cygpath >/dev/null 2>&1; then
    [[ "$file" == /* || "$file" == *~* ]] && file=$(aes_win_long "$file")
    [[ "$root" == /* || "$root" == *~* ]] && root=$(aes_win_long "$root")
  fi
  # Relative path: it is already relative to the repo.
  if [[ ! "$file" =~ ^([a-zA-Z]:)?/ ]]; then printf '%s' "$file"; return; fi
  lf=$(tr '[:upper:]' '[:lower:]' <<< "$file"); lr=$(tr '[:upper:]' '[:lower:]' <<< "$root")
  if [[ "$lf" == "$lr"/* ]]; then printf '%s' "${file:${#root}+1}"; fi
}

# Current branch and its .scope file (task/<ID>/<TASK> → specs/<ID>/<TASK>.scope).
aes_branch() { git -C "$1" rev-parse --abbrev-ref HEAD 2>/dev/null; }
# The .scope of the branch's task; for an integration group (task/<ID>/TASK-001+TASK-002, 04 §5),
# one per task, separated by spaces.
aes_scope_file() {
  local branch="$1" item t out=""
  if [[ "$branch" =~ ^task/([^/]+)/([^/]+)$ ]]; then
    item=${BASH_REMATCH[1]}
    for t in ${BASH_REMATCH[2]//+/ }; do out+="${out:+ }specs/$item/$t.scope"; done
    printf '%s' "$out"
  fi
}

# Does the relative path match any glob of the .scope files (one or several: an integration group)?
aes_in_scope() {
  local rel="$1" scope glob
  shift
  for scope in "$@"; do
    while IFS= read -r glob || [[ -n "$glob" ]]; do
      glob="${glob%%#*}"; glob="${glob//[[:space:]]/}"; glob="${glob//$'\r'/}"
      [[ -z "$glob" ]] && continue
      # shellcheck disable=SC2053  # the glob must be evaluated as a pattern
      [[ "$rel" == $glob ]] && return 0
    done < "$scope"
  done
  return 1
}

# aes_count_block <rule>: notes that a rule refused something (2.26.0), so a refusal repeated item after item is seen
# (09 §2; Akashic_finance: the same cd refused in seven items, and no record of it). Only the time, the rule and the role: never the command. The
# item comes from the branch, else from the session's reservation; otherwise it is left without an item. It never fails.
aes_count_block() {
  [[ -z "${AES_AGREE:-}" ]] || return 0   # aes-agree.mjs asks, nobody was refused
  [[ "$1" != nobody-approves ]] || return 0   # expected without a person, and corrected on the spot: not a lesson
  local cwd main item branch sid lock found=()
  cwd=$(aes_get '.cwd' 2>/dev/null); [[ -d "$cwd" ]] || cwd=$PWD
  main=$(git -C "$cwd" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || return 0
  main=${main%/.git}; [[ -d "$main" ]] || return 0
  branch=$(git -C "$cwd" rev-parse --abbrev-ref HEAD 2>/dev/null)
  if [[ "$branch" =~ ^(qa|spec|chore|task)/([A-Z]{2,4}-[0-9]+) ]]; then item=${BASH_REMATCH[2]}
  else
    sid=$(aes_get '.session_id' 2>/dev/null); sid=${sid:-${AES_SESSION_ID:-}}
    for lock in "$main"/.aes/locks/item-*/owner; do
      [[ -n "$sid" && -f "$lock" ]] && grep -qF "session=$sid" "$lock" && { lock=${lock%/owner}; found+=("${lock##*/item-}"); }
    done
    (( ${#found[@]} == 1 )) && item=${found[0]}
  fi
  mkdir -p "$main/.aes${item:+/items/$item}" || return 0
  printf '%s\t%s\t%s\n' "$(date '+%Y-%m-%d %H:%M')" "$1" "${AES_ROLE:-orchestrator}" >> "$main/.aes${item:+/items/$item}/blocks.tsv"
} 2>/dev/null

# aes_block -r <rule> <reason> [<allowed way>] [<refused part>]: refuses the call. The rule is a fixed short name. Every refusal ends with what to do next, so
# a role can tell a command to correct from an action nobody gave it (Akashic_finance US-003: five BLOCKED reports
# came from refusals that said neither which part was refused nor what was allowed; 06 §6.1).
aes_block() {
  if [[ "$1" == -r ]]; then aes_count_block "$2" || true; shift 2; fi
  {
    printf 'AES [%s]: %s\n' "${AES_ROLE:-orchestrator}" "$1"
    [[ -z "${3:-}" ]] || printf '  Refused part: %s\n' "$(cut -c1-300 <<< "$3")"
    if [[ -n "${2:-}" ]]; then printf '  Do this instead: %s\n' "$2"
    elif [[ -n "${AES_ROLE:-}" ]]; then echo '  There is no allowed way for this role: end with BLOCKED and quote this message.'
    else echo '  There is no allowed way: ask the human and quote this message.'; fi
  } >&2
  exit 2
}

# Does another live process hold the "servers" lock (aes-lock.sh)? Then the ports it uses are its own:
# a role working in parallel did not leave them taken (04 §5). Prints the owner.
servers_lock_holder() {
  local root owner pid
  root=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)" 2>/dev/null) || return 1
  owner=$(cat "$root/.aes/locks/servers/owner" 2>/dev/null) || return 1
  pid=$(sed -nE 's/^pid=([0-9]+).*/\1/p' <<< "$owner")
  [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null || return 1
  printf '%s\n' "$owner"
}

# Is a process listening on the port? Linux: /proc/net/tcp(6) (does not depend on ss/netstat).
# Windows/macOS: netstat (whose output may be localized: ESCUCHANDO). Used by subagent-gate.sh and .claude/scripts/aes-oc.sh.
port_listening() {
  local port="$1" hex
  if [[ -r /proc/net/tcp ]]; then
    local files=(/proc/net/tcp)
    [[ -r /proc/net/tcp6 ]] && files+=(/proc/net/tcp6)
    hex=$(printf '%04X' "$port")
    awk -v h=":${hex}" '$4 == "0A" && substr($2, length($2) - 4) == h { found = 1 } END { exit !found }' \
      "${files[@]}" 2>/dev/null
  elif command -v netstat >/dev/null 2>&1; then
    { netstat -ano 2>/dev/null || netstat -an 2>/dev/null; } | grep -iE "[:.]${port}[[:space:]].*(LISTENING|ESCUCHANDO|LISTEN)" >/dev/null
  else
    return 1
  fi
}
