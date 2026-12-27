#!/usr/bin/env bash
# AES — Environment check before delegating (aes-cycle §0, step 6).
#
# It checks in one go everything a role needs to work on this machine, so the human is asked
# for whatever is missing in a single round instead of discovering it task by task:
#   1. AES tools (git, jq, node, npm, gh, openssl);
#   2. identity: the GitHub App's token and its permissions (no Workflows: 06 §10), or a gh session;
#   3. OpenCode, if any role goes there: version, the options aes-oc.sh uses and that each model answers;
#   4. the stack: the checks in AES_DOCTOR_CHECKS in .claude/aes.env;
#   5. this machine (2.21.0): what breaks when the same folder is opened from another system (a disk that
#      Windows and Linux share) or on a new machine. With --fix it repairs what it can, without touching a
#      versioned file: worktrees linked by relative paths, files that differ only in line endings or in the
#      executable bit, node_modules installed for another platform, AES's tools for this platform.
#
# Usage: bash .claude/scripts/aes-doctor.sh [--fix] [--no-ping] [--only aes|identity|opencode|stack|machine]
#        bash .claude/scripts/aes-doctor.sh --probe rust|dotnet|node    (a minimal build)
#
# AES_DOCTOR_CHECKS: one check per line, "description|command". The command runs with
# bash at the repository's root and passes if it exits with 0. "probe:<stack>" builds a minimal project
# in a temporary folder (it detects, e.g., a compiler without a linker or without an SDK):
#   AES_DOCTOR_CHECKS="
#   Rust (cargo and linker)|probe:rust
#   Web (Node)|probe:node
#   Playwright browsers|npx --prefix tests/acceptance playwright --version
#   Docker|probe:docker
#   "
# "probe:docker" (2.18.1): `docker info`; if the engine is not running and Docker Desktop is installed, it
# starts it and waits up to AES_DOCKER_WAIT seconds (90): on Windows it does not start with the session, and
# every item began with a human opening it (Akashic_finance BUG-001…003).
# Exit: 0 = all good (there may be "!" warnings); 1 = something is missing ("✗").
set -uo pipefail

# --- Minimal builds -------------------------------------------------------------------------------
probe() {
  local t rc=0; t=$(mktemp -d)
  case "$1" in
    rust)
      command -v cargo >/dev/null || { echo "cargo is missing (install rustup)"; rm -rf "$t"; return 1; }
      # The project's toolchain (2.21.0): the probe runs in a temporary folder, where rustup would use the
      # default one and miss what the project pins (rust-toolchain.toml or rust-toolchain).
      local tc=""
      local pr=${root:-$(git rev-parse --show-toplevel 2>/dev/null || pwd)}   # --probe runs before root is set
      for tc in "$pr/rust-toolchain.toml" "$pr/rust-toolchain"; do [[ -f "$tc" ]] && break; tc=""; done
      # Into the temporary folder BEFORE cargo new (2.21.1): cargo new already needs a toolchain, and on a
      # machine with no rustup default it found none (Akashic_finance on Linux).
      (cd "$t" && { [[ -z "$tc" ]] || cp "$tc" .; } && cargo new --vcs none -q aesprobe && cd aesprobe \
        && cargo build -q) || rc=$? ;;
    dotnet)
      command -v dotnet >/dev/null || { echo "dotnet is missing"; rm -rf "$t"; return 1; }
      (cd "$t" && dotnet new console -o aesprobe >/dev/null && dotnet build aesprobe -nologo -v q) || rc=$? ;;
    node)
      if ! command -v node >/dev/null || ! command -v npm >/dev/null; then echo "node or npm is missing"; rm -rf "$t"; return 1; fi
      (cd "$t" && npm init -y >/dev/null && node -e 'process.exit(0)') || rc=$? ;;
    docker)
      command -v docker >/dev/null || { echo "docker is missing"; rm -rf "$t"; return 1; }
      if ! docker info >/dev/null 2>&1; then
        local app="" waited=0 wait_s=${AES_DOCKER_WAIT:-90}
        for app in "${ProgramFiles:-/c/Program Files}/Docker/Docker/Docker Desktop.exe" "/c/Program Files/Docker/Docker/Docker Desktop.exe" /Applications/Docker.app; do
          [[ -e "$app" ]] && break; app=""
        done
        if [[ -n "$app" ]]; then
          echo "The Docker engine is not running: starting Docker Desktop and waiting up to ${wait_s} s…"
          if [[ "$app" == *.app ]]; then open -a Docker; else ("$app" >/dev/null 2>&1 &); fi
        elif command -v systemctl >/dev/null && systemctl --user list-unit-files docker-desktop.service >/dev/null 2>&1; then
          echo "Starting docker-desktop (systemd --user)…"; systemctl --user start docker-desktop 2>/dev/null
        fi
        until docker info >/dev/null 2>&1 || (( waited >= wait_s )); do sleep 3; waited=$((waited + 3)); done
        docker info >/dev/null 2>&1 || { echo "the Docker engine is not running (start Docker Desktop, or the docker service)"; rc=1; }
      fi ;;
    *) echo "unknown probe: $1 (rust, dotnet, node or docker)"; rc=2 ;;
  esac
  rm -rf "$t"; return $rc
}
if [[ "${1:-}" == --probe ]]; then probe "${2:-}"; exit $?; fi

ping=1; only=""; fix=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --no-ping) ping=0 ;;
    --fix) fix=1 ;;
    --only) only=${2:?}; shift ;;
    *) sed -n '2,/^set -uo/p' "$0" | sed '$d'; exit 2 ;;
  esac
  shift
done

root=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)") \
  || { echo "aes-doctor: you are not inside a git repository." >&2; exit 1; }
cd "$root" || exit 1
overrides=$(env | grep -E '^(AES_BIND_|AES_OC_|AES_DOCTOR_)[A-Z_]*=' || true)
# shellcheck source=/dev/null
[[ -f .claude/aes.env ]] && source .claude/aes.env
while IFS= read -r kv; do [[ -n "$kv" ]] && export "${kv?}"; done <<< "$overrides"

fails=0; warns=0
ok()   { printf '  ✓ %s\n' "$*"; }
bad()  { printf '  ✗ %s\n' "$*"; fails=$((fails + 1)); }
warn() { printf '  ! %s\n' "$*"; warns=$((warns + 1)); }
section() { [[ -z "$only" || "$only" == "$1" ]] || return 1; printf '\n%s\n' "$2"; }

# Runs a command with a time limit, without `timeout` (macOS does not ship it). $1 seconds, $2 log.
limited() {
  local secs=$1 log=$2 t=0; shift 2
  "$@" > "$log" 2>&1 &
  local pid=$!
  while kill -0 "$pid" 2>/dev/null; do
    sleep 1; t=$((t + 1))
    if (( t >= secs )); then kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null; return 124; fi
  done
  wait "$pid"
}

# --- 1. AES tools ---------------------------------------------------------------------------------
if section aes "AES tools"; then
  if [[ -f .claude/agents/verifier.md && -f CLAUDE.md ]]; then ok "project root: $root"
  else bad "this folder has no .claude/agents or CLAUDE.md: open Claude Code inside the project"; fi
  ok "bash ${BASH_VERSION%%(*}"
  for c in git jq node npm gh openssl; do
    if command -v "$c" >/dev/null; then ok "$c"; else bad "$c is missing from the PATH"; fi
  done
  # A contract, a skill or CLAUDE.md that asks for a command its hook refuses ends as a BLOCKED role (2.26.0).
  if command -v node >/dev/null && [[ -f .claude/scripts/aes-agree.mjs ]]; then
    if out=$(node .claude/scripts/aes-agree.mjs 2>&1); then ok "${out##*$'\n'}"
    else while IFS= read -r l; do bad "$l"; done < <(grep -vE '^FAIL|^Instructions' <<< "$out"); fi
  fi
  if command -v node >/dev/null && node .claude/scripts/aes-board.mjs --check-hook >/dev/null 2>&1; then
    ok "backlog board: regenerated by itself after each pull (.aes/board.html)"
  else
    warn "the board is not regenerated by itself on this machine (git hooks are not versioned): node .claude/scripts/aes-board.mjs --install-hook"
  fi
  # Open Code Review (05 §7.1): installed once here, so no role needs the network for it.
  if [[ "${AES_OCR:-1}" == 1 ]]; then
    if ocr_ver=$(bash .claude/scripts/aes-ocr.sh version 2>/dev/null) && [[ "$ocr_ver" == *"v${AES_OCR_VERSION:-1.14.4}"* ]]; then
      ok "Open Code Review ${AES_OCR_VERSION:-1.14.4} (delegation mode, this machine's cache)"
    else
      bad "Open Code Review ${AES_OCR_VERSION:-1.14.4} could not be installed: bash .claude/scripts/aes-ocr.sh install (it needs npm and the npm registry)"
    fi
    [[ -f .opencodereview/rule.json ]] || warn "no .opencodereview/rule.json: the review uses only OCR's language rules (the orchestrator writes it at inception, 01 §2.3)"
    fam=${AES_OCR_FAMILY:-deepseek}; prog=${AES_BIND_PROGRAMMER:-claude}
    if [[ -n "$fam" ]] && [[ "$prog" == *"$fam"* || ( "$prog" == claude* && "$fam" == claude ) ]]; then
      warn "the local second review ($fam) is from the programmer's family ($prog): it adds less independence (05 §7.1)"
    fi
  else
    bad "Open Code Review is required: remove AES_OCR=0"
  fi
  if command -v opencode >/dev/null; then ok "local second review: $(git config --local --get aes.ocrModel || echo deepseek/deepseek-flash)"
  else bad "local second review requires OpenCode on PATH"; fi
  push_mode=$(python3 .claude/scripts/aes-preflight.py --mode 2>/dev/null || echo unknown)
  if ! python3 .claude/scripts/aes-preflight.py --check-hook; then bad "the AES pre-push hook is missing: bash .claude/scripts/aes-machine.sh setup"
  elif [[ $push_mode == quick ]]; then ok "pre-push: quick checks, no containers (AES_PREFLIGHT)"
  elif [[ $push_mode != full ]]; then bad "AES_PREFLIGHT must be quick or full"
  elif python3 -c 'import yaml' && command -v act >/dev/null && docker info >/dev/null 2>&1; then
    ok "pre-push: the whole CI job (PyYAML, act and Docker)"
  else bad "AES_PREFLIGHT=full requires Python with PyYAML, act and running Docker"; fi
  # Semgrep (05 §7), the same fixed version for every role (aes-todo FL-012).
  if [[ "${AES_SAST:-1}" != 0 ]]; then
    if [[ $push_mode == full ]]; then
      image=$(git config --local --get aes.preflightImage || echo catthehacker/ubuntu:act-latest)
      image_id=$(docker image inspect --format '{{.Id}}' "$image" 2>/dev/null || true)
      probe="$(git rev-parse --path-format=absolute --git-common-dir)/aes-semgrep-probe"
      key="$image_id/${AES_SEMGREP_VERSION:-1.187.0}/usr/local/bin"
      if [[ -n "$image_id" && -f "$probe" && "$(cat "$probe")" == "$key" ]]; then
        ok "Semgrep verified for this image and version"
      elif docker run --rm -e PIPX_BIN_DIR=/usr/local/bin -e SEMGREP_ENABLE_VERSION_CHECK=0 \
          "$image" bash -ec 'pipx install "semgrep==$1" >/dev/null && semgrep --version' _ "${AES_SEMGREP_VERSION:-1.187.0}"; then
        [[ -z "$image_id" ]] || printf '%s\n' "$key" > "$probe"
        ok "Semgrep available in $image"
      else
        bad "Semgrep installation or PATH failed in $image"
      fi
    fi
    if bash .claude/scripts/aes-semgrep.sh install >/dev/null 2>&1; then
      ok "Semgrep ${AES_SEMGREP_VERSION:-1.187.0} (this machine's cache)"
    else
      bad "Semgrep ${AES_SEMGREP_VERSION:-1.187.0} could not be installed: bash .claude/scripts/aes-semgrep.sh install (it needs Python 3.9+ and pip)"
    fi
  fi
  # The code map (10 §5, 2.25.0): every role finds code with it.
  if bash .claude/scripts/aes-map.sh install >/dev/null 2>&1; then ok "code map: Graphify ${AES_GRAPHIFY_VERSION:-0.9.92} (this machine's cache)"
  else bad "the code map's Graphify ${AES_GRAPHIFY_VERSION:-0.9.92} could not be installed: bash .claude/scripts/aes-map.sh install (it needs Python 3.10+ and pip)"; fi
  # The stack contract (05 §14, 2.5): what the repository contains against the adapter, and its tools.
  if [[ -f ci/stack-check.sh ]]; then
    if out=$(bash ci/stack-check.sh --tools 2>&1); then ok "stack: $(sed -n 's/^AES stack: OK — //p' <<< "$out")"
    else while IFS= read -r l; do bad "stack: ${l#::error::AES stack: }"; done < <(grep '^::error::' <<< "$out"); fi
  fi
  # The profile's mandatory sections (2.3, aes-todo FL-010): a missing one stops the cycle, it does not
  # only warn. They are found by their standard reference, whatever the project's language.
  prof=docs/project-profile.md
  if [[ -f "$prof" ]]; then
    for sec in "06 §6.2" "05 §7.1" "02 §9" "05 §13" "06 §9"; do
      if grep -qE "^## .*\($sec\)" "$prof"; then ok "profile: section ($sec)"
      else bad "profile: the section ($sec) is missing from $prof (copy it from docs/aes/templates/project-profile.template.md and fill it in before the next item)"; fi
    done
  fi
fi

# --- 2. Identity ----------------------------------------------------------------------------------
if section identity "Identity (${AES_IDENTITY:-app})"; then
  if [[ "${AES_IDENTITY:-app}" == personal ]]; then
    if gh auth status >/dev/null 2>&1; then ok "gh session active (personal mode)"; else bad "gh auth status fails: gh auth login"; fi
  elif tok=$(bash .claude/scripts/gh-app-token.sh 2>&1) && [[ "$tok" == ghs_* ]]; then
    ok "GitHub App token"
    why=$(bash .claude/scripts/gh-app-token.sh --reaches 2>&1 >/dev/null); case $? in
      0) ok "the app is installed on this repository" ;;
      4) bad "$why" ;;
      *) warn "could not check that the app is installed on this repository: $why" ;;
    esac
    perms=$(bash .claude/scripts/gh-app-token.sh --permissions 2>/dev/null || echo '{}')
    for p in contents pull_requests statuses; do
      v=$(jq -r --arg p "$p" '.[$p] // "none"' <<< "$perms")
      if [[ "$v" == write ]]; then ok "app: $p = write"; else bad "app: $p = $v (write is needed; adjust it in the app and accept the change in the installation)"; fi
    done
    if [[ "$(jq -r '.workflows // "none"' <<< "$perms")" != none ]]; then
      warn "app: it has the workflows permission. AES leaves it at \"No access\" so that the agents cannot change the CI that judges them (06 §10); you apply workflow changes with .claude/scripts/aes-workflow.sh"
    else ok "app: no workflows permission (as AES asks)"; fi
  else
    bad "no app token: $tok"
  fi
fi

# --- 3. OpenCode -----------------------------------------------------------------------------------
models=()
# Every binding: each role's and each model level's (AES_BIND_<ROLE>_<LEVEL>).
for v in $(compgen -v AES_BIND_); do
  b=${!v}
  case "$b" in
    opencode:*/*) ;;
    claude|claude:*|claude@*)
      claude_used=1
      if [[ ! "$b" =~ ^claude(:[^@]+)?(@(low|medium|high|xhigh|max))?$ ]]; then
        bad "$v=\"$b\": the Claude binding is claude[:<model>][@<low|medium|high|xhigh|max>]"
      fi ;;
    codex|codex:*|codex@*)
      codex_used=1
      if [[ ! "$b" =~ ^codex(:[^@]+)?(@(minimal|low|medium|high|xhigh))?$ ]]; then
        bad "$v=\"$b\": the Codex binding is codex[:<model>][@<minimal|low|medium|high|xhigh>]"
      fi ;;
    *) bad "$v=\"$b\" is not a valid binding (claude[:<model>][@<effort>], opencode:<provider>/<model> or codex[:<model>][@<effort>])" ;;
  esac
  if [[ "$b" == opencode:* ]]; then
    m=${b#opencode:}; seen=0
    for x in "${models[@]:-}"; do [[ "$x" == "$m" ]] && seen=1; done
    (( seen )) || models+=("$m")
  fi
done
if (( ${#models[@]} > 0 )) && section opencode "OpenCode (${models[*]})"; then
  if ! command -v opencode >/dev/null; then
    bad "opencode is missing from the PATH"
  else
    # Only the number: depending on the version and the install, it prints "2.2.7", "v2.2.7" or "opencode v2.2.7".
    raw=$(opencode --version 2>/dev/null | tr -d '\r' || true)
    ver=$(grep -oE '[0-9]+(\.[0-9]+)+' <<< "$raw" | head -n1); ver=${ver:-${raw:-?}}
    if [[ " ${AES_OC_TESTED:-} " == *" $ver "* ]]; then ok "opencode $ver (tested with AES)"
    else warn "opencode $ver is not among the tested versions (${AES_OC_TESTED:-none}); its options are checked"; fi
    help=$(opencode run --help 2>&1 || true); missing=""
    for flag in --agent --model --format --session --title; do grep -q -- "$flag" <<< "$help" || missing+=" $flag"; done
    if [[ -z "$missing" ]]; then ok "opencode run accepts aes-oc.sh's options"; else bad "opencode run does not accept:$missing (aes-oc.sh will not work)"; fi
    for m in "${models[@]}"; do
      [[ "$m" == *-free ]] && warn "$m is free: the plan cuts long sessions off at its usage limit (429). Use it only for trying things out"
      (( ping )) || continue
      log=$(mktemp)
      if limited 240 "$log" opencode run -m "$m" --format json "Answer only: OK" \
         && jq -cR 'fromjson? | objects' "$log" 2>/dev/null | jq -se 'any(.[]; .type == "text") and (any(.[]; .type == "error") | not)' >/dev/null; then
        ok "$m answers"
      else
        msg=$(jq -cR 'fromjson? | objects | select(.type == "error") | (.error.data.message // .error.name)' "$log" 2>/dev/null | tr -d '"' | tail -n 1)
        bad "$m does not answer: ${msg:-$(tail -n 2 "$log" | tr '\n' ' ')} (key, balance or connection: opencode auth list)"
      fi
      rm -f "$log"
    done
  fi
fi

# --- 3a. Families (2.19.0): a recommendation, never a block ---------------------------------------
family() {  # claude | openai (codex) | <provider> (opencode:<provider>/…)
  case "$1" in claude|claude:*) echo claude ;; codex|codex:*|codex@*) echo openai ;; opencode:*) b=${1#opencode:}; echo "${b%%/*}" ;; *) echo "$1" ;; esac
}
if section aes "Families of the roles"; then
  fp=$(family "${AES_BIND_PROGRAMMER:-claude}"); fv=$(family "${AES_BIND_VERIFIER:-claude}")
  fa=$(family "${AES_BIND_AUDITOR:-claude}")
  for pair in "verifier:$fv:AES_BIND_VERIFIER" "auditor:$fa:AES_BIND_AUDITOR"; do
    IFS=: read -r who f var <<< "$pair"
    if [[ "$fp" == "$f" ]]; then
      warn "the $who and the programmer run on the same family ($fp): allowed, but a model reviewing its own kind of mistakes catches fewer (06 §12). Recommended: $var on another family, if you have one."
    else ok "programmer on $fp, $who on $f"; fi
  done
fi

# --- 3b. Codex CLI (2.15.0) ------------------------------------------------------------------------
if (( ${codex_used:-0} )) && section opencode "Codex CLI"; then
  if out=$(bash .claude/scripts/aes-codex.sh check 2>&1); then ok "$out"; else bad "$out"; fi
  if [[ -f .codex/hooks.json ]]; then ok ".codex/hooks.json routes Codex's tools to AES's hooks"; else bad "no .codex/hooks.json: Codex's writes would not be checked"; fi
fi

# --- 3b'. Codex as the orchestrator (2.21.0) ----------------------------------------------------------
# Only when Codex is on this machine: it reads AGENTS.md and .agents/skills/, runs AES's hooks once trusted, and
# delegates the roles bound to Claude with aes-claude.sh (claude -p).
if command -v codex >/dev/null 2>&1 && section opencode "Codex as the orchestrator"; then
  if [[ -f AGENTS.md ]] && grep -q 'CLAUDE.md' AGENTS.md; then ok "AGENTS.md sends Codex to CLAUDE.md"
  else warn "no AGENTS.md pointing to CLAUDE.md: Codex opened here starts without AES's instructions (aes-update.sh brings it)"; fi
  if [[ -f .agents/skills/aes-cycle/SKILL.md ]]; then ok "AES's skills in .agents/skills (Codex's folder)"
  else warn "no .agents/skills/aes-cycle: Codex does not see AES's skills (aes-update.sh brings them)"; fi
  [[ -f .codex/hooks.json ]] || bad "no .codex/hooks.json: Codex as the orchestrator would run without AES's hooks"
  if (( ${claude_used:-0} )); then
    if out=$(bash .claude/scripts/aes-claude.sh check 2>&1); then ok "roles bound to Claude, from Codex: $out"
    else warn "roles bound to Claude cannot run from Codex here: $out (with Claude Code as the orchestrator they are subagents)"; fi
  fi
fi

# --- 3c. Third-party skills (2.16.0) ---------------------------------------------------------------
# They live at user level (aes-skills.sh): each one of docs/aes/skills.lock must be in the folder of each
# harness that uses it (~/.claude/skills; ~/.agents/skills if a role uses Codex), at the locked version.
if [[ -s docs/aes/skills.lock ]] && grep -qvE '^[[:space:]]*(#|$)' docs/aes/skills.lock && section aes "Third-party skills"; then
  while IFS= read -r line; do
    case "$line" in "✓ "*) ok "${line#✓ }" ;; "✗ "*) bad "${line#✗ }" ;; *) ok "$line" ;; esac
  done < <(bash .claude/scripts/aes-skills.sh check 2>&1 || true)
fi

# A plugin that brings its own way of working (2.26.0, 06 §6.2): its skills ask to be used before any answer, and plan,
# open worktrees and close branches their own way, over the cycle's. A warning, never a stop: it is the human's settings.
if command -v jq >/dev/null; then
  flows=$(for f in "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/settings.json" .claude/settings.json .claude/settings.local.json; do
    [[ -f "$f" ]] && jq -c '.enabledPlugins // {} | if type == "object" then . else {} end' "$f" 2>/dev/null; done \
    | jq -rs 'add // {} | to_entries[] | select(.value != false and (.key | test("^(superpowers|pstack|compound-engineering|feature-dev|spec-kit|ralph)[^@]*(@|$)"))) | .key')
  if [[ -n "$flows" ]] && section aes "Other workflows"; then
    while IFS= read -r p; do warn "the plugin $p brings its own workflow and competes with aes-cycle. Only in this project: \"enabledPlugins\": {\"$p\": false} in .claude/settings.json (or settings.local.json, only for you)"; done <<< "$flows"
  fi
fi

# The project's own skills (2.26.0, 09 §8). A warning: a skill that went stale stops no item.
if [[ -f .claude/scripts/aes-learn.mjs ]] && out=$(node .claude/scripts/aes-learn.mjs list 2>/dev/null) && [[ -n "$out" ]] && section aes "The project's own skills"; then
  if out=$(node .claude/scripts/aes-learn.mjs check 2>&1); then ok "$out"
  else while IFS= read -r line; do [[ "$line" == "  - "* ]] && warn "${line#  - }"; done <<< "$out"; fi
fi

# --- 4. Stack --------------------------------------------------------------------------------------
if section stack "Project stack (AES_DOCTOR_CHECKS)"; then
  n=0
  while IFS= read -r line; do
    line=${line%$'\r'}; [[ -z "${line// /}" || "$line" == \#* ]] && continue
    desc=${line%%|*}; cmd=${line#*|}; n=$((n + 1)); log=$(mktemp)
    if [[ "$cmd" == probe:* ]]; then probe "${cmd#probe:}" > "$log" 2>&1; rc=$?
    else bash -c "$cmd" > "$log" 2>&1; rc=$?; fi
    if (( rc == 0 )); then ok "$desc"; else bad "$desc: $(tail -n 3 "$log" | tr '\n' ' ')"; fi
    rm -f "$log"
  done <<< "${AES_DOCTOR_CHECKS:-}"
  (( n > 0 )) || warn "AES_DOCTOR_CHECKS is empty: no stack checks. If there is already a stack ADR, the orchestrator proposes them (including a minimal build)"
  # CI pulls from addresses that share the public registries' limits (2.26.0). A project with its own copies says so.
  if [[ -f ci/aes-images.sh && ! -f ci/ci-images.sh ]]; then
    out=$(bash ci/aes-images.sh missing)
    [[ -z "$out" ]] || warn "container images with no copy of CI's own, so a public registry's limit can stop CI: add them to ci/aes-images.txt (a spec/ or chore/ PR): ${out//$'\n'/, }"
  fi
fi

# --- 5. This machine (2.21.0) ------------------------------------------------------------------------
# The same folder opened from another system, or a new machine. Nothing here changes a versioned file.
# shellcheck disable=SC1091  # aes-machine.sh, next to this script
source .claude/scripts/aes-machine.sh
if section machine "This machine ($(aes_platform))"; then
  fixed() { printf '  ✓ %s (fixed)\n' "$*"; }
  # bash 4+: macOS ships 3.2, and AES's scripts use mapfile and associative arrays.
  if (( BASH_VERSINFO[0] < 4 )); then bad "bash ${BASH_VERSION%%(*} is too old (AES needs 4+): brew install bash (macOS), then open a new terminal"; fi
  if [[ "$(aes_os)" == darwin ]]; then
    for c in gsed gdate; do command -v "$c" >/dev/null || warn "$c is missing (brew install gnu-sed coreutils): some project scripts may expect GNU tools"; done
  fi
  # The app's key: the path in .claude/settings.local.json may be the other system's.
  given=""; [[ -r .claude/settings.local.json ]] && given=$(jq -r '.env.AES_APP_PRIVATE_KEY // empty' .claude/settings.local.json 2>/dev/null | tr -d '\r')
  if [[ -n "$given" || -n "$(aes_config_get AES_APP_ID)" ]]; then
    if key=$(aes_app_key "$given"); then
      if [[ -n "$given" && "$key" != "${given/#\~/$HOME}" ]]; then ok "the app's key on this machine: $key (settings.local.json has $given, another system's)"
      else ok "the app's key: $key"; fi
    else
      bad "the app's key is not on this machine ($given). Copy the .pem to $HOME/.aes/${given##*[/\\]}, or set AES_APP_PRIVATE_KEY in $(aes_config_file): neither touches the project"
    fi
  fi
  # Line endings fixed by the repository (2.21.0): without an eol rule, Windows' core.autocrlf decides them.
  if ! grep -q 'eol: lf' < <(git check-attr eol -- CLAUDE.md 2>/dev/null); then
    warn "no eol rule in .gitattributes: each system's git decides the line endings (bash scripts fail with CRLF). AES's seed: '* text=auto eol=lf'"
  fi
  # Worktrees linked by absolute paths break when another system mounts the folder elsewhere (C:/… and
  # /mnt/…). Git 2.48+ can link them by relative paths.
  gv=$(git --version | sed -nE 's/^git version ([0-9]+)\.([0-9]+).*/\1 \2/p')
  read -r gmaj gmin <<< "$gv"
  if (( gmaj > 2 || (gmaj == 2 && gmin >= 48) )); then
    if [[ "$(git config --bool worktree.useRelativePaths 2>/dev/null)" == true ]]; then ok "worktrees linked by relative paths"
    elif (( fix )); then
      git config worktree.useRelativePaths true
      mapfile -t wt_paths < <(git worktree list --porcelain | sed -n 's/^worktree //p' | tail -n +2)
      git worktree repair "${wt_paths[@]}" >/dev/null 2>&1 || true
      fixed "worktrees linked by relative paths (worktree.useRelativePaths, then git worktree repair)"
    else warn "worktrees are linked by absolute paths: another system that mounts this folder elsewhere loses them (--fix)"; fi
  else
    warn "git $(git --version | cut -d' ' -f3) cannot link worktrees by relative paths (2.48+): on a folder shared with another system they break"
  fi
  broken=$(git worktree list --porcelain | grep -c '^prunable' || true)
  if (( broken > 0 )); then
    if (( fix )); then git worktree repair >/dev/null 2>&1 || true; fi
    broken=$(git worktree list --porcelain | grep -c '^prunable' || true)
    if (( broken == 0 )); then fixed "worktrees repaired"; else warn "$broken worktree(s) point to a folder that is not here: git worktree prune, if their work is pushed"; fi
  fi
  # Files that differ only in line endings (checked out with CRLF by another system) or in the executable bit.
  # git status, not git diff: with an eol rule, a file checked out with CRLF shows as modified to status while
  # diff, which normalizes, shows nothing.
  if changed=$(git status --porcelain --untracked-files=no 2>/dev/null | sed -nE 's/^.M (.*)$/\1/p') && [[ -n "$changed" ]]; then
    # --name-only ignores --ignore-cr-at-eol; --numstat leaves out a file whose only change is the CRs.
    real=$(git diff --ignore-cr-at-eol --numstat 2>/dev/null | cut -f3-)
    crlf=$(comm -23 <(sort <<< "$changed") <(sort <<< "$real"))
    if [[ -n "$crlf" ]]; then
      n=$(grep -c . <<< "$crlf")
      if (( fix )); then
        git config core.autocrlf false
        xargs -d '\n' git checkout -- < <(printf '%s\n' "$crlf") 2>/dev/null
        fixed "$n file(s) differed only in line endings: restored, and core.autocrlf=false in this repository"
      else warn "$n file(s) differ only in line endings (another system checked them out with CRLF): --fix restores them"; fi
    fi
    mapfile -t mode_files < <(git diff --summary 2>/dev/null | sed -nE 's/^ mode change [0-9]+ => [0-9]+ //p')
    modes=${#mode_files[@]}
    if (( modes > 0 )) && [[ -z "$(git diff --ignore-cr-at-eol --numstat -- "${mode_files[@]}" | awk '$1 != 0 || $2 != 0')" ]]; then
      if (( fix )); then git config core.fileMode false; fixed "$modes file(s) differed only in the executable bit: core.fileMode=false in this repository"
      else warn "$modes file(s) differ only in the executable bit (a disk without Unix permissions): --fix sets core.fileMode=false"; fi
    fi
  fi
  # node_modules installed by another system: native packages are published per platform (esbuild, rollup,
  # swc…: <name>-<os>-<arch>). Some there, none for this one: the folder belongs to the other system.
  case "$(aes_os)" in windows) nos=win32 ;; *) nos=$(aes_os) ;; esac
  while IFS= read -r nm; do
    [[ -n "$nm" ]] || continue
    plats=$(find "$nm" -maxdepth 2 -type d -name '*-*' 2>/dev/null | grep -E -- '[-/](win32|linux|darwin)-(x64|arm64)(-[a-z]+)?$' | sed -E 's/.*[-/](win32|linux|darwin)-(x64|arm64).*/\1-\2/' | sort -u)
    [[ -n "$plats" ]] || continue
    if grep -qx "$nos-$(aes_arch)" <<< "$plats"; then ok "${nm%/node_modules}/node_modules: for this platform"; continue; fi
    dir=$(dirname "$nm")
    if (( fix )); then
      if (cd "$dir" && if [[ -f package-lock.json ]]; then npm ci --no-audit --no-fund --loglevel=error; else npm install --no-audit --no-fund --loglevel=error; fi) >/dev/null 2>&1; then
        fixed "$dir/node_modules reinstalled for $(aes_platform) (it had $(paste -sd' ' <<< "$plats"))"
      else bad "$dir/node_modules is for $(paste -sd' ' <<< "$plats"), and npm could not reinstall it here"; fi
    else bad "$dir/node_modules was installed by another system ($(paste -sd' ' <<< "$plats")): --fix reinstalls it for $(aes_platform)"; fi
  done < <(find . -maxdepth 4 -type d -name node_modules -not -path '*/node_modules/*' -not -path './.aes/*' 2>/dev/null | sed 's|^\./||')
  # A Rust target folder used by both systems works (each keeps its own artifacts) but rebuilds the shared
  # parts each time; CARGO_TARGET_DIR per system, in your shell's profile, avoids it.
  if [[ -d target/debug ]] && [[ -z "${CARGO_TARGET_DIR:-}" ]]; then
    if [[ "$(aes_os)" != windows ]] && compgen -G 'target/debug/*.exe' >/dev/null; then
      warn "target/ also holds Windows builds: for builds per system, export CARGO_TARGET_DIR=target/$(aes_platform) in your shell's profile"
    elif [[ "$(aes_os)" == windows ]] && grep -q . < <(find target/debug -maxdepth 1 -type f -perm -u+x ! -name '*.*' -print -quit 2>/dev/null); then
      warn "target/ also holds another system's builds: for builds per system, set CARGO_TARGET_DIR=target/$(aes_platform)"
    fi
  fi
  ok "AES's tools for this platform: $(aes_tools_dir)"
fi

echo
if (( fails > 0 )); then echo "$fails thing(s) missing (✗). Resolve them all before delegating$( (( fix )) || echo ' (--fix repairs what it can on this machine)')."; exit 1; fi
if (( warns > 0 )); then echo "Environment ready ($warns \"!\" warnings)."; else echo "Environment ready."; fi
