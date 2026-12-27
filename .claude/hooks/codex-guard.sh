#!/usr/bin/env bash
# AES — Layer L2 for the roles that run in Codex CLI (2.15.0, standard/06 §9, §12).
#
# It duplicates no rule: it translates each Codex PreToolUse call into Claude Code's hook format and runs the
# same scripts (.claude/hooks/bash-guard.sh and role-guard.sh), like .opencode/plugin/aes-guard.js does for
# OpenCode. .codex/hooks.json calls it for `Bash` (shell commands) and `apply_patch` (every file edit).
# A block (exit 2, its reason on stderr) reaches the model as the tool's refusal.
#
# The role comes from AES_ROLE, set by aes-codex.sh, or from .aes/role in the worktree (if Codex does not
# pass the environment to its hooks). Without either, Codex is the ORCHESTRATOR (2.21.0, AGENTS.md): the same
# hooks run as for Claude Code's main session (no agent_type), so it does not write code or tests, does not
# cd into a worktree, and so on. Before 2.21.0 it did nothing then, and Codex orchestrated unguarded.
# Each call leaves .aes/codex-hook-seen, so aes-codex.sh can tell that the hooks really ran.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
input=$(cat)
top=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
role=${AES_ROLE:-}
[[ -z "$role" && -f "$top/.aes/role" ]] && role=$(tr -d '[:space:]' < "$top/.aes/role")
if [[ -n "$role" ]]; then
  mkdir -p "$top/.aes" 2>/dev/null && date -u +%FT%TZ > "$top/.aes/codex-hook-seen" 2>/dev/null
fi
command -v jq >/dev/null || { echo "AES (${role:-orchestrator}): jq is missing, the action cannot be checked. Report BLOCKED." >&2; exit 2; }

tool=$(jq -r '.tool_name // ""' <<< "$input")
cwd=$(jq -r '.cwd // empty' <<< "$input"); cwd=${cwd:-$top}
run() {  # run <script> <json>
  local out rc
  out=$(printf '%s' "$2" | AES_ROLE="$role" bash "$here/$1" 2>&1 >/dev/null); rc=$?
  if (( rc == 2 )); then printf '%s\n' "${out:-AES (${role:-orchestrator}): action blocked.}" >&2; exit 2; fi
  return 0
}

case "$tool" in
  Bash|exec_command|shell|local_shell)
    # ["bash", "-lc", "<command>"]: the command, with its own quotes.
    cmd=$(jq -r '.tool_input.command // .tool_input.cmd // "" | if type != "array" then . elif length == 3 and (.[1] | test("^-l?c$")) then .[2] else join(" ") end' <<< "$input")
    run bash-guard.sh "$(jq -nc --arg r "$role" --arg c "$cwd" --arg x "$cmd" \
      '{agent_type: $r, cwd: $c, hook_event_name: "PreToolUse", tool_name: "Bash", tool_input: {command: $x}}')"
    ;;
  apply_patch|Edit|Write)
    # The patch text names every file it adds, updates, deletes or moves to.
    patch=$(jq -r '.tool_input.command // .tool_input.input // .tool_input.patch // "" | if type == "array" then join("\n") else . end' <<< "$input")
    files=$(sed -nE 's/^\*\*\* (Add|Update|Delete) File: (.+)$/\2/p; s/^\*\*\* Move to: (.+)$/\1/p' <<< "$patch")
    if [[ -z "$files" ]]; then
      echo "AES (${role:-orchestrator}): a file edit whose files could not be read from the patch; the action cannot be checked. Report BLOCKED." >&2; exit 2
    fi
    while IFS= read -r f; do
      f=${f%$'\r'}; [[ -n "$f" ]] || continue
      [[ "$f" == /* ]] || f="$cwd/$f"
      run role-guard.sh "$(jq -nc --arg r "$role" --arg c "$cwd" --arg p "$f" \
        '{agent_type: $r, cwd: $c, hook_event_name: "PreToolUse", tool_name: "Write", tool_input: {file_path: $p}}')"
    done <<< "$files"
    ;;
esac
exit 0
