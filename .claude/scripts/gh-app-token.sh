#!/usr/bin/env bash
# AES — Generates (or reuses) an installation token of the agents' GitHub App.
#
# The token lasts 1 hour. It is cached and renewed when less than 5 minutes are left.
# Requires: bash, openssl, curl, jq (all come with Git for Windows except jq).
#
# Variables:
#   AES_APP_ID               the app's numeric ID (the app's General page → "App ID")
#   AES_APP_INSTALLATION_ID  the installation's ID (URL .../settings/installations/<id>)
#   AES_APP_PRIVATE_KEY      path to the .pem, with forward slashes: ~/.aes/aes-agent.pem (~ works on every system)
# Inside Claude Code they arrive through the "env" block of .claude/settings.local.json (which does NOT go to git).
# From any other terminal, if they are not defined, they are read from that same file, then from this machine's
# ~/.config/aes/app.env (2.21.0). The key's path is the one that works on this machine (aes-machine.sh): a
# project folder that Windows and Linux share keeps one settings.local.json, with one system's path in it.
#
# Usage: token=$(bash .claude/scripts/gh-app-token.sh)
#        bash .claude/scripts/gh-app-token.sh --permissions   the token's permissions (JSON), e.g. to see
#                                                          whether the app has "workflows": "write"
#        bash .claude/scripts/gh-app-token.sh --reaches [<owner/repo>]   is this repository (origin by default) one of
#                                                          those the app is installed on? 0 yes · 4 no, and it says what
#                                                          to click · 3 could not ask. Reading a public repository
#                                                          proves nothing: any token can (2.26.0)
set -euo pipefail
want_perms=0; reaches=""
case "${1:-}" in
  "") ;;
  --permissions) want_perms=1 ;;
  --reaches) reaches=${2:-$(git remote get-url origin 2>/dev/null | sed -nE 's#.*github\.com[:/]([^/]+/[^/]+)$#\1#p' | sed 's/\.git$//')}
    [[ -n "$reaches" ]] || { echo "origin is not a GitHub repository" >&2; exit 3; } ;;
  *) sed -n '2,23p' "$0" >&2; exit 2 ;;   # never the token for an option it does not know, --help included (2.26.0)
esac

if [[ -z "${AES_APP_ID:-}" || -z "${AES_APP_INSTALLATION_ID:-}" || -z "${AES_APP_PRIVATE_KEY:-}" ]]; then
  settings="$(cd "$(dirname "$0")/.." && pwd)/settings.local.json"
  if [[ -r "$settings" ]]; then
    for var in AES_APP_ID AES_APP_INSTALLATION_ID AES_APP_PRIVATE_KEY; do
      if [[ -z "${!var:-}" ]]; then
        value=$(jq -r --arg v "$var" '.env[$v] // empty' "$settings" | tr -d '\r')
        [[ -n "$value" ]] && export "$var=$value"
      fi
    done
  fi
fi

# shellcheck disable=SC1091  # aes-machine.sh, next to this script
source "$(dirname "$0")/aes-machine.sh"
for var in AES_APP_ID AES_APP_INSTALLATION_ID; do
  [[ -n "${!var:-}" ]] || { value=$(aes_config_get "$var"); [[ -n "$value" ]] && export "$var=$value"; }
done
if key=$(aes_app_key "${AES_APP_PRIVATE_KEY:-}"); then export AES_APP_PRIVATE_KEY="$key"; fi

: "${AES_APP_ID:?AES_APP_ID is missing (define it or set it in .claude/settings.local.json)}"
: "${AES_APP_INSTALLATION_ID:?AES_APP_INSTALLATION_ID is missing}"
: "${AES_APP_PRIVATE_KEY:?AES_APP_PRIVATE_KEY is missing}"
[[ -r "$AES_APP_PRIVATE_KEY" ]] || { echo "Cannot read the key on this machine: $AES_APP_PRIVATE_KEY. Put it in ~/.aes/ (same file name) or set AES_APP_PRIVATE_KEY in $(aes_config_file)." >&2; exit 1; }

cache_dir="${AES_TOKEN_CACHE_DIR:-$HOME/.aes}"
cache="$cache_dir/token-${AES_APP_INSTALLATION_ID}.json"
mkdir -p "$cache_dir"
chmod 700 "$cache_dir" 2>/dev/null || true

if [[ -n "$reaches" ]]; then
  tok=$(bash "$0") || exit 3
  repos=$(GH_TOKEN=$tok gh api --paginate 'installation/repositories?per_page=100' --jq '.repositories[].full_name' 2>/dev/null) || { echo "GitHub did not say which repositories the app is installed on" >&2; exit 3; }
  grep -qixF -- "$reaches" <<< "$repos" && exit 0
  echo "the agents' app is not installed on $reaches, so it cannot push, open PRs or merge there. Only the web can add it: https://github.com/settings/installations/$AES_APP_INSTALLATION_ID → Repository access → add ${reaches#*/} → Save" >&2
  exit 4
fi

now=$(date +%s)

# 1. Reuse the cached token if more than 5 minutes are left.
if [[ -s "$cache" ]]; then
  expires_at=$(jq -r '.expires_at // empty' "$cache" 2>/dev/null || true)
  if [[ -n "$expires_at" ]]; then
    # jq instead of date -d: it works the same on Linux, macOS and Git Bash.
    exp_epoch=$(jq -rn --arg t "$expires_at" '$t | sub("\\.[0-9]+Z$"; "Z") | fromdateiso8601' 2>/dev/null || echo 0)
    # With --permissions, a cache older than 1.4.1 (without permissions) is no use: it is renewed.
    if (( exp_epoch - now > 300 )) && { (( ! want_perms )) || jq -e '.permissions' "$cache" >/dev/null 2>&1; }; then
      if (( want_perms )); then jq '.permissions' "$cache"; else jq -r '.token' "$cache"; fi
      exit 0
    fi
  fi
fi

# 2. Sign a JWT (RS256) with the app's private key. Valid for 9 minutes.
b64url() { openssl base64 -A | tr '+/' '-_' | tr -d '='; }
header=$(printf '{"alg":"RS256","typ":"JWT"}' | b64url)
payload=$(printf '{"iat":%d,"exp":%d,"iss":"%s"}' "$((now - 60))" "$((now + 540))" "$AES_APP_ID" | b64url)
signature=$(printf '%s.%s' "$header" "$payload" | openssl dgst -sha256 -sign "$AES_APP_PRIVATE_KEY" | b64url)
jwt="$header.$payload.$signature"

# 3. Exchange the JWT for an installation token.
response=$(curl -sS -X POST \
  -H "Authorization: Bearer $jwt" \
  -H "Accept: application/vnd.github+json" \
  -H "X-GitHub-Api-Version: 2022-11-28" \
  "https://api.github.com/app/installations/${AES_APP_INSTALLATION_ID}/access_tokens")

token=$(jq -r '.token // empty' <<< "$response")
if [[ -z "$token" ]]; then
  echo "GitHub did not return a token: $(jq -r '.message // .' <<< "$response")" >&2
  exit 1
fi

umask 077
jq '{token, expires_at, permissions}' <<< "$response" > "$cache"
if (( want_perms )); then jq '.permissions' <<< "$response"; else printf '%s\n' "$token"; fi
