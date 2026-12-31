#!/usr/bin/env bash
# AES — Delegating a role to Codex CLI (2.15.0, standard/06 §12: role binding).
#
# For the roles whose binding in .claude/aes.env starts with "codex": "codex", "codex:<model>",
# "codex@<effort>" or "codex:<model>@<effort>" (2.15.1), e.g. AES_BIND_PROGRAMMER="codex:gpt-6.3-astra@low"
# and AES_BIND_PROGRAMMER_HIGH="codex:gpt-6.3-astra@high". The effort is Codex's reasoning effort
# (model_reasoning_effort): minimal, low, medium, high or xhigh, as the model allows; without one, the
# Codex default (or AES_CODEX_EFFORT). Codex runs on the human's ChatGPT plan (codex login) or an OpenAI key. It does what
# aes-oc.sh does for OpenCode:
#   1. opens the branch's worktree (aes-wt.sh) and writes the role in .aes/role;
#   2. runs `codex exec` there with the role's contract in the prompt, no GitHub or app credentials in the
#      environment. L1 = Codex's sandbox (workspace-write: the worktree, plus the repository's git directory
#      so it can commit); L2 = .codex/hooks.json → .claude/hooks/codex-guard.sh (the same hooks);
#   3. checks that the hooks really ran (.aes/codex-hook-seen): a role that edited files with no hook is
#      a failed gate, never a pass;
#   4. applies the end-of-role gate (.claude/hooks/subagent-gate.sh); if it fails, resumes the session ONCE;
#   5. records tokens in .aes/costs.csv (USD 0 on a ChatGPT plan: it is the plan's quota) and prints the
#      role's report.
#
# Usage:
#   aes-codex.sh run <role> <branch> [--model <model>] [--effort <effort>] [--] [additional instructions…]
#   aes-codex.sh check            is codex installed and signed in, and does it accept the options used here
#
# It is long: the orchestrator launches it in the background and waits for the notification.
# Exit: 0 the role finished and passed the gate · 3 gate red, hooks not applied, or BLOCKED · 4 Codex failed
#       (not signed in, plan limit, network, incompatible version) · 6 servers on AES_PORTS · 2 wrong usage.
#
# Options in .claude/aes.env: AES_CODEX_SANDBOX (workspace-write; danger-full-access leaves only the hooks,
# as with a Claude Code subagent), AES_CODEX_NETWORK (1: the sandbox may reach the network, for cargo/npm),
# AES_CODEX_ADD_DIRS (more writable directories, e.g. "~/.cargo ~/.npm"), AES_CODEX_TIMEOUT (3600 s),
# AES_CODEX_EFFORT (the effort when the binding names none).
set -uo pipefail

root=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
cd "$root" || exit 2
overrides=$(env | grep -E '^(AES_BIND_|AES_CODEX_)[A-Z_]*=' || true)
# shellcheck source=/dev/null
[[ -f .claude/aes.env ]] && source .claude/aes.env
while IFS= read -r kv; do [[ -n "$kv" ]] && export "${kv?}"; done <<< "$overrides"
die() { echo "aes-codex: $*" >&2; exit 2; }
needed=(--json --sandbox --cd --add-dir --output-last-message --dangerously-bypass-hook-trust --trust)

check() {
  command -v codex >/dev/null || { echo "aes-codex: codex is missing from the PATH (npm install -g @openai/codex)." >&2; return 4; }
  command -v jq >/dev/null || { echo "aes-codex: jq is missing from the PATH." >&2; return 4; }
  local help f
  help=$(codex exec --help 2>&1 || true)
  for f in "${needed[@]}"; do
    grep -q -- "$f" <<< "$help" || { echo "aes-codex: this Codex ($(codex --version 2>/dev/null)) does not accept '$f' in codex exec." >&2; return 4; }
  done
  if ! codex login status >/dev/null 2>&1; then echo "aes-codex: Codex is not signed in: run codex login (your ChatGPT account)." >&2; return 4; fi
  echo "aes-codex: $(codex --version 2>/dev/null), signed in, options OK."
}

cmd=${1:-}; shift || true
case "$cmd" in
  check) check; exit $? ;;
  run) ;;
  *) sed -n '2,/^set -uo/p' "$0" | sed '$d'; exit 2 ;;
esac

role=${1:-}; branch=${2:-}; shift 2 || die "usage: aes-codex.sh run <role> <branch> [--model m] [--effort e] [--] [instructions]"
# 2.19.0: the verifier too. A family other than the programmer's is a recommendation (06 §12), not a
# restriction: a project may run every role on one harness (aes-doctor.sh warns).
case "$role" in programmer|mechanic|qa|verifier|auditor) ;; *) die "role cannot be delegated to Codex: '$role' (qa, programmer, mechanic, verifier or auditor)" ;; esac
model=""; effort=""
while (( $# )); do
  case "$1" in
    --model) model=${2:?}; shift 2 ;;
    --effort) effort=${2:?}; shift 2 ;;
    --) shift; break ;;
    *) break ;;
  esac
done
extra="$*"
if [[ -z "$model" && -z "$effort" ]]; then
  b=$(bash .claude/scripts/aes-bind.sh "$role" "$branch") || exit 2
  [[ "$b" =~ ^codex(:[^@]+)?(@[a-z]+)?$ ]] || die "the binding of '$role' for $branch is '${b:-empty}', not Codex (codex[:<model>][@<effort>])."
  model=${BASH_REMATCH[1]#:}; effort=${BASH_REMATCH[2]#@}
fi
effort=${effort:-${AES_CODEX_EFFORT:-}}
case "$effort" in ""|minimal|low|medium|high|xhigh) ;; *) die "unknown reasoning effort '$effort' (minimal, low, medium, high or xhigh)" ;; esac
check >/dev/null || { check; exit 4; }

# shellcheck source=/dev/null
source .claude/hooks/lib.sh
busy=""; for port in ${AES_PORTS:-}; do port_listening "$port" && busy+=" $port"; done
if [[ -n "$busy" ]] && ! servers_lock_holder >/dev/null; then
  echo "aes-codex: there are servers listening on:$busy (the demo?). The end-of-role gate would fail. Stop them and run again." >&2; exit 6
fi

if [[ "$branch" =~ ^task/([^/]+)/([^/]+)$ ]]; then item=${BASH_REMATCH[1]}; task="${BASH_REMATCH[1]}/${BASH_REMATCH[2]}"
elif [[ "$branch" =~ ^qa/([A-Z]+-[0-9]+) ]]; then item=${BASH_REMATCH[1]}; task=$item
elif [[ "$branch" =~ ^(chore|spec)/([A-Z]+-[0-9]+) ]]; then item=${BASH_REMATCH[2]}; task=$item
elif [[ "$branch" =~ ^audit/(.+)$ ]]; then item=${BASH_REMATCH[1]}; task="audit ${BASH_REMATCH[1]}"   # 2.19.0
else die "unrecognized branch: '$branch'"; fi

if [[ $branch == task/* ]]; then python3 .claude/scripts/aes-task.py check "$branch" || { rc=$?; if [[ $rc == 75 ]]; then exit 75; fi; exit 3; }; fi
AES_RUN_ID=$(python3 -c 'import uuid; print(uuid.uuid4())') || exit 3
export AES_RUN_ID
python3 "$root/.claude/scripts/aes-lease.py" run "$branch" || exit 3
cleanup_lease() {
  if [[ -n ${wt:-} && -d "$wt" ]]; then rm -f "$wt/.aes/role"; fi
  python3 "$root/.claude/scripts/aes-lease.py" release "$branch"
}
trap cleanup_lease EXIT
wt=$(bash .claude/scripts/aes-wt.sh open "$branch" --deps | tail -n1)
[[ -d "$wt" ]] || die "could not open the worktree of $branch"
mkdir -p .aes "$wt/.aes"
exclude="$(git rev-parse --path-format=absolute --git-common-dir)/info/exclude"
grep -qxF '.aes/' "$exclude" 2>/dev/null || echo '.aes/' >> "$exclude"
printf '%s\n' "$role" > "$wt/.aes/role"; rm -f "$wt/.aes/codex-hook-seen"
for f in .aes/*-pending.md; do [[ -f "$f" ]] && cp "$f" "$wt/.aes/"; done
stamp=$(date -u +%Y%m%dT%H%M%SZ)
runs="$root/.aes/runs/${branch//\//-}"; mkdir -p "$runs"   # absolute: Codex runs in the worktree
ev1="$runs/$stamp.codex.jsonl"; ev2="$runs/$stamp.codex.retry.jsonl"; last="$runs/$stamp.last.md"; gatelog="$runs/$stamp.gate.log"

# The contract, without its frontmatter: Codex has no agent files of its own.
contract=$(awk 'NR == 1 && /^---$/ { fm = 1; next } fm && /^---$/ { fm = 0; next } !fm' ".claude/agents/$role.md")
prompt="Delegated AES role: $role. The main-session orchestration rules do not apply to this role. Preserve project safeguards and follow this contract.
$contract

---
You are the AES $role role, following the contract above. Project language: ${AES_LANG:-en} (write everything in it). Item: $task. You are already in your own checkout of the branch $branch: do not switch branches, push or open PRs (the orchestrator does that). Read the files in specs/$item/ the contract indicates. AES's hooks check every command and edit (2.18.1, Akashic_finance FL-BUG-001-3, FL-BUG-004-1): change files only with your edit tool, not with an inline script (python -c, node -e) (a file with a UTF-8 BOM: bash ci/aes-bom.sh --fix). A refusal of a hook that says \"Do this instead\" is a correction: do that and go on. Only if it gives no allowed way, report BLOCKED with the refusal as it was printed. End with your final report in the contract's format, starting with the proposed status."
[[ -n "$extra" ]] && prompt+=$'\n\nOrchestrator instructions:\n'"$extra"

sandbox=${AES_CODEX_SANDBOX:-workspace-write}
# Codex loads a project's hooks only from a trusted project, and runs them only once trusted. The worktree is
# a new path each time: --trust marks it trusted, --dangerously-bypass-hook-trust runs AES's hooks (their
# source is the repository, reviewed like any code). The proof that they ran comes afterwards.
args=(--json --cd "$wt" --dangerously-bypass-hook-trust --skip-git-repo-check)
[[ "${AES_CODEX_TRUST:-1}" == 1 ]] && args+=(--trust)
model_args=(); [[ -n "$model" ]] && model_args=(--model "$model")
args+=("${model_args[@]}")
# Codex has no dedicated flag for the effort: the config key (also accepted by exec resume).
effort_args=(); [[ -n "$effort" ]] && effort_args=(-c "model_reasoning_effort=$effort")
args+=(${effort_args[@]+"${effort_args[@]}"})
# What the role may do. A session does not remember it: resumed without it, it had no network and nothing it could write,
# so it reached neither the test database nor Semgrep's rules (Akashic_salud EN-003, 2.26.2). It goes before "resume".
box=(--sandbox "$sandbox")
if [[ "$sandbox" == workspace-write ]]; then
  box+=(--add-dir "$(git rev-parse --path-format=absolute --git-common-dir)")
  # Codex keeps the git directory of the checkout it works in read-only, also inside a folder it may write: named, it
  # opens. Without it a role cannot commit, and Semgrep cannot compare with the base (2.26.1, codex-cli 0.180.0).
  box+=(--add-dir "$(git -C "$wt" rev-parse --absolute-git-dir)")
  # The locks every worktree shares: the ports are the machine's in the sandbox too (2.26.1, aes-lock.sh).
  mkdir -p "$root/.aes/locks"; box+=(--add-dir "$root/.aes/locks")
  for d in ${AES_CODEX_ADD_DIRS:-}; do d=${d/#\~/$HOME}; [[ -d "$d" ]] && box+=(--add-dir "$d"); done
  [[ "${AES_CODEX_NETWORK:-1}" == 1 ]] && box+=(-c 'sandbox_workspace_write.network_access=true')
fi

codex_run() {  # codex_run <events file> <codex exec args…>; a watchdog cuts it at AES_CODEX_TIMEOUT
  local out=$1; shift
  ( unset AES_APP_ID AES_APP_INSTALLATION_ID AES_APP_PRIVATE_KEY GH_TOKEN GITHUB_TOKEN GH_ENTERPRISE_TOKEN
    export AES_ROLE="$role"; cd "$wt" && exec codex exec "$@" ) > "$out" 2>> "$runs/$stamp.err" &
  local pid=$! t=0 limit=${AES_CODEX_TIMEOUT:-3600}
  while kill -0 "$pid" 2>/dev/null; do
    sleep 2; t=$((t + 2))
    (( t >= limit )) && { kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null; echo "aes-codex: exceeded AES_CODEX_TIMEOUT (${limit}s)." >> "$runs/$stamp.err"; return 124; }
  done
  wait "$pid"
}
ev() { local f; for f in "$@"; do [[ -s "$f" ]] && jq -cR 'fromjson? | objects' "$f"; done; return 0; }

record() {  # record <status> <event files…>
  local st=$1; shift; local u
  u=$(ev "$@" | jq -rs '[.[] | select(.type == "turn.completed") | .usage] as $u
        | [($u | length), ($u | map(.input_tokens // 0) | add // 0), ($u | map(.output_tokens // 0) | add // 0),
           ($u | map(.reasoning_output_tokens // 0) | add // 0), ($u | map(.cached_input_tokens // 0) | add // 0)] | map(tostring) | join(" ")' 2>/dev/null)
  read -r steps tin tout treas tcache <<< "${u:-0 0 0 0 0}"
  local csv=.aes/costs.csv
  [[ -f "$csv" ]] || echo "fecha_utc,elemento,rama,rol,modelo,sesion,pasos,entrada,salida,razonamiento,cache,usd_opencode,usd_estimado,estado" > "$csv"
  observed=$(python3 "$root/.claude/scripts/aes-turns.py" "${thread:-}" "$steps") || observed=unknown
  echo "Codex models by turn: $observed (requested: ${model:-default})" >&2
  printf '%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,0,0,%s\n' "$stamp" "$item" "$branch" "$role" "codex:$observed${effort:+@$effort}" "${thread:-}" \
    "$steps" "$tin" "$tout" "$treas" "$tcache" "$st" >> "$csv" || true
  COST_LINE="$steps turns · $tin input · $tout output · $treas reasoning · $tcache cached (the ChatGPT plan's quota, or your OpenAI key)"
}

echo "aes-codex: $role on $branch with codex${model:+ ($model)}${effort:+, effort $effort} (worktree $wt, sandbox $sandbox)" >&2
: > "$runs/$stamp.err"; rc=0
initial=$(git -C "$wt" rev-parse HEAD) || exit 3
dirty=$(git -C "$wt" status --porcelain -- . ':!.aes') || exit 3
codex_run "$ev1" "${box[@]}" "${args[@]}" --output-last-message "$last" "$prompt" || rc=$?
thread=$(ev "$ev1" | jq -rs 'map(select(.type == "thread.started") | .thread_id) | first // ""')
errors=$(ev "$ev1" | jq -rs 'map(select(.type == "turn.failed" or .type == "error") | (.error.message // .message // "error")) | join("\n")')
if [[ $rc -ne 0 || -z "$thread" || -n "$errors" ]]; then
  record codex-error "$ev1"
  echo "aes-codex: Codex failed (code $rc)." >&2
  [[ -n "$errors" ]] && printf '%s\n' "$errors" >&2
  grep -qiE 'usage limit|rate limit|429|quota' <<< "$errors$(cat "$runs/$stamp.err")" \
    && echo "aes-codex: it is the plan's usage limit: wait for it to reset, or bind the role to Claude or OpenCode for now." >&2
  tail -n 5 "$runs/$stamp.err" >&2
  echo "aes-codex: the commits the role managed to make are still on $branch." >&2
  exit 4
fi

gate() { jq -n --arg r "$role" --arg c "$wt" '{agent_type: $r, cwd: $c, stop_hook_active: false}' | bash .claude/hooks/subagent-gate.sh > /dev/null 2> "$1"; }
# The hooks must have run whenever the role ran a command or edited a file.
hooks_missing() {
  [[ -f "$wt/.aes/codex-hook-seen" ]] && return 1
  ev "$@" | jq -se 'any(.[]; .type == "item.completed" and (.item.type == "command_execution" or .item.type == "file_change"))' >/dev/null
}
# shellcheck disable=SC2016  # the backticks are part of the pattern
blocked_re='(estado( propuesto)?|(proposed )?status)[^a-z]{0,4}[:=][[:space:]*`]*BLOCKED|^[[:space:]*`#-]*BLOCKED'
empty_block() {
  [[ $role == programmer || $role == qa ]] &&
    [[ $(git -C "$wt" rev-parse HEAD) == "$initial" && -z "$dirty" ]] &&
    [[ -z "$(git -C "$wt" status --porcelain -- . ':!.aes')" ]] &&
    grep -qiE "$blocked_re" "$last" &&
    ! grep -qiE 'permission denied|denegado|refused|quota|rate limit|missing credential|human decision' "$last"
}
status=ok files=("$ev1")
if hooks_missing "${files[@]}"; then
  status=hooks-missing
  echo "aes-codex: the role ran commands or edited files and AES's hooks never ran: nothing checked its writes. Treated as a failed gate." >&2
  echo "aes-codex: open codex once in the project and trust its hooks with /hooks, or check .codex/hooks.json; then run the role again." >&2
elif ! gate "$gatelog" || empty_block; then
  echo "aes-codex: gate failed or empty BLOCKED; resuming the session once." >&2
  msg="The gate failed or your BLOCKED report had no changes. Continue from the baseline within your role. Respect refusals and report a concrete blocker if you cannot proceed.
$(cat "$gatelog")
Fix it without touching protected tests or leaving the surface and give your final report again, or end with BLOCKED and the cause."
  rm -f "$last" "$wt/.aes/codex-hook-seen"
  rc=0
  codex_run "$ev2" "${box[@]}" resume "$thread" --json --dangerously-bypass-hook-trust --skip-git-repo-check \
     "${model_args[@]}" "${effort_args[@]}" --output-last-message "$last" "$msg" || rc=$?
  files+=("$ev2")
  if (( rc != 0 )) || ! ev "$ev2" | jq -se 'any(.[]; .type=="turn.completed") and all(.[]; .type!="turn.failed" and .type!="error")' >/dev/null; then
    record codex-error "${files[@]}"
    echo "Codex resume failed ($rc). Inspect $ev2" >&2
    exit 4
  fi
  if hooks_missing "$ev2"; then status=hooks-missing; fi
  if [[ ! -s "$last" ]]; then
    ev "$ev2" | jq -rs '[.[] | select(.item.type == "agent_message") | .item.text] | last // ""' > "$last"
    grep -q '[^[:space:]]' "$last" || status=blocked
  fi
  if empty_block; then echo "Second empty BLOCKED. Stop and ask the owner about a higher model tier." >&2; fi
  gate "$gatelog.2" || { status=gate-failed; gatelog="$gatelog.2"; }
fi

final=$(cat "$last" 2>/dev/null)
[[ -n "$final" ]] || final=$(ev "${files[@]}" | jq -rs '[.[] | select(.type == "item.completed" and .item.type == "agent_message") | .item.text] | last // ""')
[[ $status == ok ]] && grep -qiE "$blocked_re" <<< "$final" && status=blocked
record "$status" "${files[@]}"

base=$(cd "$wt" && bash .claude/scripts/aes-base.sh 2>/dev/null || echo origin/dev)
{
  echo "=== AES · $role · $branch · codex $observed${effort:+ @$effort} ==="
  echo "Gate status: $status"
  echo "Usage: $COST_LINE"
  echo "Session: $thread (events in $runs/)"
  echo "--- commits ---"; git -C "$wt" log --oneline "$base"..HEAD 2>/dev/null
  echo "--- files ---"; git -C "$wt" diff --stat "$base"...HEAD 2>/dev/null | tail -n 20
  [[ $status == gate-failed ]] && { echo "--- gate ---"; tail -n 30 "$gatelog"; }
  echo "--- role report ---"; printf '%s\n' "$final"
}
if [[ -z "$(git -C "$wt" status --porcelain -- . ':!.aes' 2>/dev/null)" ]]; then
  bash .claude/scripts/aes-wt.sh close "$branch" >/dev/null 2>&1 || true
else
  echo "(The worktree $wt stays open: it has uncommitted changes.)"
fi
[[ $status == ok ]] && exit 0 || exit 3
