#!/usr/bin/env bash
# AES — Delegating a role to Claude Code from an orchestrator that is not Claude Code (2.21.0, 06 §12).
#
# With Claude Code as the orchestrator, a role bound to "claude" is a subagent. With Codex as the orchestrator
# there are no Claude subagents: this script runs the role as its own Claude Code session, headless
# (`claude -p --agent <role>`), the way aes-codex.sh runs a Codex role:
#   1. opens the branch's worktree (aes-wt.sh) and writes the role in .aes/role;
#   2. runs `claude -p` there as the role (its contract in .claude/agents/<role>.md is the agent), with the
#      binding's model and effort, no GitHub or app credentials in the environment. L2 = the project's hooks,
#      which see the role through AES_ROLE (hooks/lib.sh);
#   3. applies the end-of-role gate (.claude/hooks/subagent-gate.sh); if it fails, resumes the session ONCE;
#   4. records tokens and cost in .aes/costs.csv and prints the role's report.
#
# Binding: "claude", "claude:<model>", "claude@<effort>" or "claude:<model>@<effort>" (effort: low, medium,
# high, xhigh or max, as the model allows).
#
# Usage:
#   aes-claude.sh run <role> <branch> [--model <model>] [--effort <effort>] [--] [additional instructions…]
#   aes-claude.sh check          is claude installed, signed in, and does it accept the options used here
#
# Cost: on a subscription plan, `claude -p` draws from the plan's Agent SDK credit, apart from interactive use.
# It is long: the orchestrator launches it in the background and waits for it to end.
# Exit: 0 the role finished and passed the gate · 3 gate red or BLOCKED · 4 Claude failed (not signed in, limit,
#       network) · 6 servers on AES_PORTS · 2 wrong usage.
#
# Options in .claude/aes.env: AES_CLAUDE_PERMISSION_MODE (acceptEdits: edits; bash-guard.sh itself approves
# the commands of the kind the contracts ask for, .claude/hooks/headless.py; the rest is refused, because nobody is there
# to approve it), AES_HEADLESS_ALLOW (more programs to approve in this project; permissions.allow of its settings.json counts too), AES_CLAUDE_TIMEOUT (3600 s), AES_CLAUDE_MAX_TURNS.
set -uo pipefail

root=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
cd "$root" || exit 2
overrides=$(env | grep -E '^(AES_BIND_|AES_CLAUDE_)[A-Z_]*=' || true)
# shellcheck source=/dev/null
[[ -f .claude/aes.env ]] && source .claude/aes.env
while IFS= read -r kv; do [[ -n "$kv" ]] && export "${kv?}"; done <<< "$overrides"
die() { echo "aes-claude: $*" >&2; exit 2; }
needed=(--print --agent --model --effort --output-format --permission-mode --resume --allowedTools)

check() {
  command -v claude >/dev/null || { echo "aes-claude: claude is missing from the PATH (https://code.claude.com)." >&2; return 4; }
  command -v jq >/dev/null || { echo "aes-claude: jq is missing from the PATH." >&2; return 4; }
  local help f
  help=$(claude --help 2>&1 || true)
  for f in "${needed[@]}"; do
    grep -q -- "$f" <<< "$help" || { echo "aes-claude: this Claude Code ($(claude --version 2>/dev/null)) does not accept '$f'." >&2; return 4; }
  done
  echo "aes-claude: $(claude --version 2>/dev/null), options OK."
}

cmd=${1:-}; shift || true
case "$cmd" in
  check) check; exit $? ;;
  run) ;;
  *) sed -n '2,/^set -uo/p' "$0" | sed '$d'; exit 2 ;;
esac

role=${1:-}; branch=${2:-}; shift 2 || die "usage: aes-claude.sh run <role> <branch> [--model m] [--effort e] [--] [instructions]"
case "$role" in programmer|mechanic|qa|verifier|auditor) ;; *) die "unknown role: '$role' (qa, programmer, mechanic, verifier or auditor)" ;; esac
[[ -f ".claude/agents/$role.md" ]] || die "no contract at .claude/agents/$role.md"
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
  [[ "$b" =~ ^claude(:[^@]+)?(@[a-z]+)?$ ]] || die "the binding of '$role' for $branch is '${b:-empty}', not Claude (claude[:<model>][@<effort>])."
  model=${BASH_REMATCH[1]#:}; effort=${BASH_REMATCH[2]#@}
fi
case "$effort" in ""|low|medium|high|xhigh|max) ;; *) die "unknown effort '$effort' (low, medium, high, xhigh or max)" ;; esac
check >/dev/null || { check; exit 4; }

# shellcheck source=/dev/null
source .claude/hooks/lib.sh
busy=""; for port in ${AES_PORTS:-}; do port_listening "$port" && busy+=" $port"; done
if [[ -n "$busy" ]] && ! servers_lock_holder >/dev/null; then
  echo "aes-claude: there are servers listening on:$busy (the demo?). The end-of-role gate would fail. Stop them and run again." >&2; exit 6
fi

if [[ "$branch" =~ ^task/([^/]+)/([^/]+)$ ]]; then item=${BASH_REMATCH[1]}; task="${BASH_REMATCH[1]}/${BASH_REMATCH[2]}"
elif [[ "$branch" =~ ^qa/([A-Z]+-[0-9]+) ]]; then item=${BASH_REMATCH[1]}; task=$item
elif [[ "$branch" =~ ^(chore|spec)/([A-Z]+-[0-9]+) ]]; then item=${BASH_REMATCH[2]}; task=$item
elif [[ "$branch" =~ ^audit/(.+)$ ]]; then item=${BASH_REMATCH[1]}; task="audit ${BASH_REMATCH[1]}"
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
printf '%s\n' "$role" > "$wt/.aes/role"
for f in .aes/*-pending.md; do [[ -f "$f" ]] && cp "$f" "$wt/.aes/"; done
stamp=$(date -u +%Y%m%dT%H%M%SZ)
runs="$root/.aes/runs/${branch//\//-}"; mkdir -p "$runs"
out1="$runs/$stamp.claude.json"; out2="$runs/$stamp.claude.retry.json"; gatelog="$runs/$stamp.gate.log"

prompt="You are the AES $role role (your contract is your agent definition). Project language: ${AES_LANG:-en} (write everything in it). Item: $task. You are already in your own checkout of the branch $branch: do not switch branches, push or open PRs (the orchestrator does that). Read the files in specs/$item/ the contract indicates. AES's hooks check every command and edit. Nobody is here to approve a command, so inline scripts (python3 -c, node -e), downloads, containers and paths outside the repository and the temporary folder are refused: change files with your edit tool, read with grep, jq or sed, and use the project's scripts. A refusal of a hook that says \"Do this instead\" is a correction: do that and go on. Only if it gives no allowed way, report BLOCKED with the refusal as it was printed. End with your final report in the contract's format, starting with the proposed status."
[[ -n "$extra" ]] && prompt+=$'\n\nOrchestrator instructions:\n'"$extra"

# The files that its tools open, as headless.py says for commands: the temporary folder (the screenshots it must look at,
# its report) and the skills and libraries in the home. A list of tools takes what follows it, so a flag goes after.
openable="Read(~/.claude/skills/**),Read(~/.agents/skills/**),Read(~/.cargo/registry/**)"
for d in /tmp /var/tmp /private/tmp "${TMPDIR:-/tmp}"; do d=${d%/}; [[ $d != /?* || $openable == *"(/$d/**)"* ]] || openable+=",Read(/$d/**),Edit(/$d/**)"; done
args=(-p --allowedTools "$openable" --agent "$role" --output-format json --permission-mode "${AES_CLAUDE_PERMISSION_MODE:-acceptEdits}")
[[ -n "$model" ]] && args+=(--model "$model")
[[ -n "$effort" ]] && args+=(--effort "$effort")
[[ -n "${AES_CLAUDE_MAX_TURNS:-}" ]] && args+=(--max-turns "$AES_CLAUDE_MAX_TURNS")

claude_run() {  # claude_run <output file> <claude args…>; a watchdog cuts it at AES_CLAUDE_TIMEOUT
  local out=$1; shift
  ( unset AES_APP_ID AES_APP_INSTALLATION_ID AES_APP_PRIVATE_KEY GH_TOKEN GITHUB_TOKEN GH_ENTERPRISE_TOKEN
    export AES_ROLE="$role" AES_HEADLESS=1; cd "$wt" && exec claude "$@" ) > "$out" 2>> "$runs/$stamp.err" &
  local pid=$! t=0 limit=${AES_CLAUDE_TIMEOUT:-3600}
  while kill -0 "$pid" 2>/dev/null; do
    sleep 2; t=$((t + 2))
    (( t >= limit )) && { kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null; echo "aes-claude: exceeded AES_CLAUDE_TIMEOUT (${limit}s)." >> "$runs/$stamp.err"; return 124; }
  done
  wait "$pid"
}
field() { jq -r "$2 // empty" "$1" 2>/dev/null; }

record() {  # record <status> <output files…>
  local st=$1; shift; local u
  u=$(cat "$@" 2>/dev/null | jq -rs '[.[] | objects] as $r
        | [($r | map(.num_turns // 0) | add // 0), ($r | map(.usage.input_tokens // 0) | add // 0),
           ($r | map(.usage.output_tokens // 0) | add // 0), ($r | map(.usage.cache_read_input_tokens // 0) | add // 0),
           ($r | map(.total_cost_usd // 0) | add // 0)] | map(tostring) | join(" ")' 2>/dev/null)
  read -r steps tin tout tcache usd <<< "${u:-0 0 0 0 0}"
  local csv=.aes/costs.csv
  [[ -f "$csv" ]] || echo "fecha_utc,elemento,rama,rol,modelo,sesion,pasos,entrada,salida,razonamiento,cache,usd_opencode,usd_estimado,estado" > "$csv"
  printf '%s,%s,%s,%s,%s,%s,%s,%s,%s,0,%s,0,%s,%s\n' "$stamp" "$item" "$branch" "$role" "claude:${model:-default}${effort:+@$effort}" "${session:-}" \
    "$steps" "$tin" "$tout" "$tcache" "$usd" "$st" >> "$csv" || true
  COST_LINE="$steps turns · $tin input · $tout output · $tcache cached · USD $usd (on a plan: its Agent SDK credit)"
}

echo "aes-claude: $role on $branch with claude${model:+ ($model)}${effort:+, effort $effort} (worktree $wt)" >&2
: > "$runs/$stamp.err"; rc=0
claude_run "$out1" "${args[@]}" "$prompt" || rc=$?
session=$(field "$out1" .session_id)
if [[ $rc -ne 0 || -z "$session" || "$(field "$out1" .is_error)" == true ]]; then
  record claude-error "$out1"
  echo "aes-claude: Claude Code failed (code $rc)." >&2
  err="$(field "$out1" .result)$(cat "$runs/$stamp.err")"
  grep -qiE 'usage limit|rate limit|429|quota|credit' <<< "$err" \
    && echo "aes-claude: it is a usage limit: wait for it to reset, or bind the role to Codex or OpenCode for now." >&2
  tail -n 5 "$runs/$stamp.err" >&2
  echo "aes-claude: the commits the role managed to make are still on $branch." >&2
  exit 4
fi

gate() { jq -n --arg r "$role" --arg c "$wt" '{agent_type: $r, cwd: $c, stop_hook_active: false}' | bash .claude/hooks/subagent-gate.sh > /dev/null 2> "$1"; }
status=ok files=("$out1"); last=$(field "$out1" .result)
if ! gate "$gatelog"; then
  echo "aes-claude: the end-of-role gate failed; resuming the session once." >&2
  msg="The AES end-of-role check failed:
$(cat "$gatelog")
Fix it without touching protected tests or leaving the surface and give your final report again, or end with BLOCKED and the cause."
  claude_run "$out2" -p --allowedTools "$openable" --resume "$session" --output-format json --permission-mode "${AES_CLAUDE_PERMISSION_MODE:-acceptEdits}" "$msg" || true
  files+=("$out2"); r=$(field "$out2" .result); [[ -n "$r" ]] && last=$r
  gate "$gatelog.2" || { status=gate-failed; gatelog="$gatelog.2"; }
fi
# shellcheck disable=SC2016  # the backticks are part of the pattern
blocked_re='(estado( propuesto)?|(proposed )?status)[^a-z]{0,4}[:=][[:space:]*`]*BLOCKED|^[[:space:]*`#-]*BLOCKED'
[[ $status == ok ]] && grep -qiE "$blocked_re" <<< "$last" && status=blocked
record "$status" "${files[@]}"

base=$(cd "$wt" && bash .claude/scripts/aes-base.sh 2>/dev/null || echo origin/dev)
{
  echo "=== AES · $role · $branch · claude${model:+ $model}${effort:+ @$effort} ==="
  echo "Gate status: $status"
  echo "Usage: $COST_LINE"
  echo "Session: $session (output in $runs/)"
  echo "--- commits ---"; git -C "$wt" log --oneline "$base"..HEAD 2>/dev/null
  echo "--- files ---"; git -C "$wt" diff --stat "$base"...HEAD 2>/dev/null | tail -n 20
  [[ $status == gate-failed ]] && { echo "--- gate ---"; tail -n 30 "$gatelog"; }
  echo "--- role report ---"; printf '%s\n' "$last"
}
if [[ -z "$(git -C "$wt" status --porcelain -- . ':!.aes' 2>/dev/null)" ]]; then
  bash .claude/scripts/aes-wt.sh close "$branch" >/dev/null 2>&1 || true
else
  echo "(The worktree $wt stays open: it has uncommitted changes.)"
fi
[[ $status == ok ]] && exit 0 || exit 3
