#!/usr/bin/env bash
set -eu
[[ -n ${CLAUDE_ENV_FILE:-} ]] || exit 0
id=$(jq -er '.session_id | select(type == "string" and test("^[a-zA-Z0-9_.:-]+$"))')
printf 'export AES_SESSION_ID=%q\n' "$id" >> "$CLAUDE_ENV_FILE"
