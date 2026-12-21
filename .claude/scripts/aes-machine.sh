#!/usr/bin/env bash
# AES — What belongs to this machine, not to the project (2.21.0).
#
# A project is shared: one repository, sometimes one folder on a disk that Windows and Linux both mount.
# What depends on the machine cannot live in it: compiled tools, a virtual environment, the path of the
# app's key. This file is sourced by the scripts that need it; run on its own it prints what it found.
#
#   aes_platform     windows-x64, linux-x64, linux-arm64, darwin-arm64…
#   aes_cache_dir    the user's cache for AES, outside every project: tools installed once per platform
#                    (Windows %LOCALAPPDATA%\aes, macOS ~/Library/Caches/aes, Linux $XDG_CACHE_HOME/aes)
#   aes_tools_dir    <cache>/tools/<platform>: where Semgrep and Open Code Review go (AES_TOOLS_DIR overrides)
#   aes_config_file  this user's AES configuration on this machine: ~/.config/aes/app.env (the app's IDs and
#                    the path of its key; AES_CONFIG overrides)
#   aes_app_key      the path of the app's key that works on this machine (see below)
#
# Usage: source .claude/scripts/aes-machine.sh
#        bash .claude/scripts/aes-machine.sh           what it found on this machine
#        bash .claude/scripts/aes-machine.sh setup     prepares this machine for a project that already exists
#                                                      (a new computer, or the other system of a shared disk),
#                                                      without touching GitHub or a versioned file:
#   1. .claude/settings.local.json from this machine's app.env if there is none; if the key's path in it is
#      the other system's ~/.aes/<file>, it becomes ~/.aes/<file>, which both systems read;
#   2. the git hook that regenerates the backlog board;
#   3. the third-party skills of docs/aes/skills.lock in this user's folders (aes-skills.sh sync);
#   4. aes-doctor.sh --fix: AES's tools for this platform, worktrees, line endings, node_modules.

aes_os() {
  case "$(uname -s 2>/dev/null)" in
    MINGW*|MSYS*|CYGWIN*|Windows_NT) echo windows ;;
    Darwin) echo darwin ;;
    Linux) echo linux ;;
    *) uname -s | tr '[:upper:]' '[:lower:]' ;;
  esac
}
aes_arch() {
  case "$(uname -m 2>/dev/null)" in
    x86_64|amd64|AMD64) echo x64 ;;
    aarch64|arm64|ARM64) echo arm64 ;;
    *) uname -m ;;
  esac
}
aes_platform() { echo "$(aes_os)-$(aes_arch)"; }

aes_cache_dir() {
  if [[ -n "${AES_CACHE_DIR:-}" ]]; then echo "$AES_CACHE_DIR"; return; fi
  case "$(aes_os)" in
    windows)
      local la=${LOCALAPPDATA:-$HOME/AppData/Local}
      command -v cygpath >/dev/null 2>&1 && la=$(cygpath -m "$la")
      echo "$la/aes" ;;
    darwin) echo "$HOME/Library/Caches/aes" ;;
    *) echo "${XDG_CACHE_HOME:-$HOME/.cache}/aes" ;;
  esac
}
aes_tools_dir() { echo "${AES_TOOLS_DIR:-$(aes_cache_dir)/tools/$(aes_platform)}"; }

aes_config_file() {
  if [[ -n "${AES_CONFIG:-}" ]]; then echo "$AES_CONFIG"; return; fi
  local c="${XDG_CONFIG_HOME:-$HOME/.config}/aes/app.env"
  [[ -f "$c" || ! -f "$HOME/.aes/app.env" ]] || c="$HOME/.aes/app.env"   # 1.3.0's location
  echo "$c"
}
# A value from this machine's configuration file (app.env: KEY="value" lines), without sourcing it.
aes_config_get() {
  local f; f=$(aes_config_file)
  [[ -r "$f" ]] || return 0
  sed -nE "s/^[[:space:]]*(export[[:space:]]+)?$1=[\"']?([^\"']*)[\"']?[[:space:]]*$/\2/p" "$f" | tr -d '\r' | tail -n1
}

# The app's key on this machine. The project's .claude/settings.local.json is in the project folder, which
# another system may share (a disk both Windows and Linux mount): the path it holds may be the other one's.
# In order: the path given (AES_APP_PRIVATE_KEY, or the one from settings.local.json) if it is readable here;
# this machine's app.env; the same file name in ~/.aes/ and in the folder of app.env. Prints nothing if none.
aes_app_key() {
  local given=${1:-${AES_APP_PRIVATE_KEY:-}} c name
  given=${given/#\~/$HOME}
  [[ -n "$given" && -r "$given" ]] && { echo "$given"; return 0; }
  c=$(aes_config_get AES_APP_PRIVATE_KEY); c=${c/#\~/$HOME}
  [[ -n "$c" && -r "$c" ]] && { echo "$c"; return 0; }
  for name in "${given##*[/\\]}" "${c##*[/\\]}" aes-agent.pem; do
    [[ -n "$name" ]] || continue
    for c in "$HOME/.aes/$name" "$(dirname "$(aes_config_file)")/$name"; do
      [[ -r "$c" ]] && { echo "$c"; return 0; }
    done
  done
  return 1
}

aes_machine_setup() {
  local root settings given name tilde mail id slug botid
  root=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)") || { echo "aes-machine: not inside a git repository." >&2; return 1; }
  cd "$root" || return 1
  echo "Preparing $(aes_platform) for $(basename "$root")"
  settings=.claude/settings.local.json
  if [[ ! -f $settings ]]; then
    id=$(aes_config_get AES_APP_ID)
    if [[ -n "$id" && -f .claude/settings.local.example.json ]]; then
      slug=$(aes_config_get AES_BOT_SLUG); botid=$(aes_config_get AES_BOT_ID)
      mail="${botid}+${slug}[bot]@users.noreply.github.com"
      jq --arg id "$id" --arg inst "$(aes_config_get AES_APP_INSTALLATION_ID)" --arg key "$(aes_config_get AES_APP_PRIVATE_KEY)" \
         --arg nm "${slug}[bot]" --arg mail "$mail" \
         '.env.AES_APP_ID=$id | .env.AES_APP_INSTALLATION_ID=$inst | .env.AES_APP_PRIVATE_KEY=$key
          | .env.GIT_AUTHOR_NAME=$nm | .env.GIT_COMMITTER_NAME=$nm
          | .env.GIT_AUTHOR_EMAIL=$mail | .env.GIT_COMMITTER_EMAIL=$mail' \
         .claude/settings.local.example.json > "$settings"
      echo "  ✓ $settings from $(aes_config_file) (ignored by git)"
    else
      echo "  · no $settings and no app in $(aes_config_file): the agents use your gh session (personal mode)"
    fi
  fi
  if [[ -f $settings ]]; then
    given=$(jq -r '.env.AES_APP_PRIVATE_KEY // empty' "$settings" | tr -d '\r')
    # C:/Users/<you>/.aes/<file>, /home/<you>/.aes/<file> or /Users/<you>/.aes/<file>: the same place on
    # every system, written so that every system reads it.
    if [[ "$given" =~ ^([A-Za-z]:)?[/\\](Users|home)[/\\][^/\\]+[/\\]\.aes[/\\](.+)$ ]]; then
      name=${BASH_REMATCH[3]}
      # shellcheck disable=SC2088  # the literal ~ is the point: each system expands it to its own home
      tilde="~/.aes/$name"
      if [[ -r "$HOME/.aes/$name" ]]; then
        jq --arg k "$tilde" '.env.AES_APP_PRIVATE_KEY = $k' "$settings" > "$settings.tmp" && mv "$settings.tmp" "$settings"
        echo "  ✓ the key's path in $settings is now $tilde (both systems read it)"
      fi
    fi
    if key=$(aes_app_key "$given"); then echo "  ✓ the app's key on this machine: $key"
    else echo "  ✗ the app's key is not on this machine: copy the .pem to $HOME/.aes/${given##*[/\\]} (never into the project)"; fi
  fi
  python3 .claude/scripts/aes-preflight.py --install || return 1
  if node .claude/scripts/aes-board.mjs --install-hook >/dev/null 2>&1; then echo "  ✓ the board's git hook"; fi
  if [[ -s docs/aes/skills.lock ]] && grep -qvE '^[[:space:]]*(#|$)' docs/aes/skills.lock; then
    bash .claude/scripts/aes-skills.sh sync 2>&1 | sed 's/^/  /'
  fi
  bash .claude/scripts/aes-doctor.sh --fix --no-ping
}

if [[ "${BASH_SOURCE[0]}" == "$0" && "${1:-}" == setup ]]; then
  aes_machine_setup; exit $?
fi
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  echo "platform:  $(aes_platform)"
  echo "cache:     $(aes_cache_dir)"
  echo "tools:     $(aes_tools_dir)"
  echo "config:    $(aes_config_file)$([[ -r "$(aes_config_file)" ]] || echo ' (missing)')"
  if k=$(aes_app_key); then echo "app's key: $k"; else echo "app's key: not found on this machine"; fi
fi
