#!/usr/bin/env bash
# AES — SubagentStop. Layer L2.
# Before an AES subagent finishes:
#   - all (qa, programmer, mechanic, verifier): they must not leave servers listening on the
#     project's ports (FL-007: they contaminate the next role's evidence);
#   - programmer and mechanic: also, the local AES guard and the project's validations
#     (ci/validate.sh, if it exists).
# It blocks ONCE (stop_hook_active avoids loops): if they keep failing, the agent must
# finish reporting BLOCKED **for the human**, and the orchestrator will see it.
# When the role really ends (approved, or BLOCKED the second time), its reservation of the branch ends too: a leftover
# one stopped every later delegation until someone released it by hand (Akashic_finance ST-001, CH-020, US-003).
set -uo pipefail
# shellcheck source=/dev/null
source "$(dirname "$0")/lib.sh"

aes_read_input
AES_ROLE=$(aes_role)
case "$AES_ROLE" in qa|programmer|mechanic|verifier|auditor) ;; *) exit 0 ;; esac
second=$(aes_get '.stop_hook_active')

cwd=$(aes_get '.cwd'); [[ -z "$cwd" ]] && cwd=$PWD
root=$(git -C "$cwd" rev-parse --show-toplevel 2>/dev/null) || { [[ "$second" == true ]] && exit 0; echo "AES: missing role checkout" >&2; exit 2; }
# If the subagent worked in a worktree, the checks are done there.
main=$(dirname "$(git -C "$root" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)")
session=$(aes_get '.session_id')
session=${session:-${AES_SESSION_ID:-}}
# The end of a native role (a headless launcher ends its own reservation). The verifier and the auditor may never
# receive WorktreeRemove: their clean worktree is closed too. The others' stays, with their work, for the orchestrator.
finish_role() {
  [[ -z ${AES_RUN_ID:-} && -n "$session" && "$root" != "$main" ]] || return 0
  cd "$main" || return 1
  if [[ $AES_ROLE =~ ^(verifier|auditor)$ ]]; then
    jq -n --arg s "$session" --arg w "$root" '{session_id:$s,worktree_path:$w}' | bash "$main/.claude/hooks/worktree-remove.sh"
  else
    AES_SESSION_ID="$session" python3 "$main/.claude/scripts/aes-lease.py" finish "$(git -C "$root" branch --show-current)"
  fi
}
if [[ "$second" == true ]]; then
  # The harness may report the orchestrator's checkout: the session's only active branch says where the role was.
  if [[ "$root" == "$main" && -n "$session" ]] &&
     b=$(AES_SESSION_ID="$session" python3 "$main/.claude/scripts/aes-lease.py" gate "$(git -C "$root" branch --show-current)" "$root" 2>/dev/null); then
    root=$(bash "$main/.claude/scripts/aes-wt.sh" path "$b")
  fi
  [[ -e "$root/.git" ]] && finish_role >&2
  exit 0
fi
if [[ -n ${AES_RUN_ID:-} || -n "$session" ]]; then
  export AES_SESSION_ID="$session"
  actual=$(git -C "$root" branch --show-current) || exit 2
  expected=$(python3 "$main/.claude/scripts/aes-lease.py" gate "$actual" "$root") || exit 2
  if [[ "$actual" != "$expected" ]]; then
    root=$(bash "$main/.claude/scripts/aes-wt.sh" path "$expected") || exit 2
  fi
  [[ -e "$root/.git" && "$(git -C "$root" branch --show-current)" == "$expected" ]] || exit 2
fi
cd "$root" || exit 2

failures=()
log=$(mktemp)
# Each check writes its own output (2.18.1): the message shows the end of the checks that FAILED, not the end
# of everything. With one shared log, a failing guard showed validate.sh's last lines, which had passed
# (Akashic_finance FL-BUG-004-3: the real cause, "FAIL [budget]", was only in the session's events).
failed_logs=()
check() {  # check <name> <failure message> <command…>: runs it with its own log; on failure, keeps it
  local name=$1 msg=$2; shift 2
  local own="$log.$name"
  if "$@" >"$own" 2>&1; then { echo "=== $name: OK"; cat "$own"; } >>"$log"; rm -f "$own"; return 0; fi
  { echo "=== $name: FAIL"; cat "$own"; } >>"$log"
  failures+=("$msg"); failed_logs+=("$name|$own"); aes_count_block "gate-$name"; return 1
}

# The tests, with a limit below this hook's own (900 s in settings.json): a hook that runs out of time does not
# refuse anything, and the role would end with nothing tested (2.25.0).
limit="${AES_GATE_SECONDS:-$(sed -n 's/^AES_GATE_SECONDS=//p' .claude/aes.env 2>/dev/null | tr -d '"\r' | head -n1)}"
[[ "$limit" =~ ^[1-9][0-9]*$ ]] || limit=780
# shellcheck disable=SC2317,SC2329  # check runs it
limited() {
  command -v timeout >/dev/null 2>&1 || { "$@"; return; }
  local rc=0; timeout -k 10 "$limit" "$@" || rc=$?
  (( rc == 124 || rc == 137 )) && echo "FAIL [time] They did not end in $limit s. End again: what is already built is reused. If they still do not fit, report BLOCKED: the orchestrator adds stack_task to ci/stack.sh (only the tests a task can break) or raises AES_GATE_SECONDS in .claude/aes.env and this hook's timeout in .claude/settings.json."
  return "$rc"
}

# 0. Live servers on the project's ports.
#    Linux: /proc/net/tcp(6) (does not depend on ss/netstat). Windows/macOS: netstat.
if [[ -z "${AES_PORTS:-}" && -f .claude/aes.env ]]; then
  AES_PORTS=$(sed -n 's/^AES_PORTS=//p' .claude/aes.env | tr -d '"\r' | head -n1)
fi
AES_PORTS="${AES_PORTS:-}"
listening=""
for port in $AES_PORTS; do
  port_listening "$port" && listening+=" $port"
done
if [[ -n "$listening" ]] && holder=$(servers_lock_holder); then
  echo "AES: the ports$listening belong to a run in the servers lock ($holder); not a leftover of this role." >&2
elif [[ -n "$listening" ]]; then
  failures+=("servers are still listening on the ports:$listening. Use .claude/scripts/with-servers.sh, which stops them by itself; if you cannot stop them, report BLOCKED for the human (do not ask another agent to do it)")
fi

# 0b. No UTF-8 BOM in what the role wrote (2.18.1, Akashic_finance FL-BUG-001-2: Codex on Windows saved a test
#     with one, and only a person noticed). The role removes it itself: bash ci/aes-bom.sh --fix.
if [[ "$AES_ROLE" =~ ^(qa|programmer|mechanic)$ && -f ci/aes-bom.sh ]]; then
  check bom "files with a UTF-8 BOM (bash ci/aes-bom.sh lists them; bash ci/aes-bom.sh --fix removes it)" \
    bash ci/aes-bom.sh "$(bash .claude/scripts/aes-base.sh 2>/dev/null || echo origin/dev)" || true
fi

if [[ "$AES_ROLE" == qa && -f tests/acceptance/package.json ]]; then
  acceptance=tests/acceptance
  # shellcheck disable=SC2329  # Invoked by check.
  acceptance_check() (cd "$acceptance" && "$@")
  tools=$(jq -er '(.dependencies + .devDependencies // {}) | keys | join(" ")' "$acceptance/package.json") || failures+=("cannot read acceptance dependencies")
  for tool in $tools; do
    if [[ $tool == prettier ]]; then
      check format "acceptance formatting" acceptance_check node_modules/.bin/prettier --check . || true
    elif [[ $tool == typescript && -f "$acceptance/tsconfig.json" ]]; then
      check types "acceptance types" acceptance_check node_modules/.bin/tsc --noEmit || true
    fi
  done
fi

if [[ "$AES_ROLE" == "qa" || "$AES_ROLE" == "verifier" || "$AES_ROLE" == "auditor" ]]; then
  if (( ${#failures[@]} > 0 )); then
    printf 'AES [%s]: you cannot finish yet. %s\n' "$AES_ROLE" "${failures[*]}" >&2
    for fl in "${failed_logs[@]}"; do echo "--- ${fl%%|*} ---" >&2; tail -n 30 "${fl#*|}" >&2; rm -f "${fl#*|}"; done
    rm -f "$log"; exit 2
  fi
  finish_role || exit 2
  rm -f "$log"; exit 0
fi

# 1. Local AES guard (same rules as CI) against the base branch (origin/dev, or origin/main in a hotfix).
#    Defer human approval decisions to the PR. Technical violations still block.
branch=$(aes_branch "$root")
scope=$(aes_scope_file "$branch")
if [[ -n "$scope" ]]; then
  check guard "AES guard" env BASE_REF="$(bash .claude/scripts/aes-base.sh)" TASK_SCOPE_FILE="$scope" bash ci/aes-guard.sh --preflight || true
fi

# 1b. A train (2.18.0): the files in conflict without markers, and the project's validations; the merge is
#     committed by the orchestrator (aes-train.sh continue), so it is not "uncommitted changes".
if [[ "$branch" == train/* ]]; then
  main=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)")
  while IFS= read -r f; do
    [[ -n "$f" ]] && grep -qE '^(<<<<<<<|=======|>>>>>>>)( |$)' "$f" 2>/dev/null && failures+=("$f still has conflict markers")
  done < "$main/.aes/train/scope" 2>/dev/null
  if [[ -f ci/validate.sh ]]; then check validate "the project's validations (ci/validate.sh)" bash ci/validate.sh || true; fi
# 2. Uncommitted changes: the work must end up in commits.
elif [[ -n "$(git status --porcelain --untracked-files=normal -- . ':!**/bin/**' ':!**/obj/**')" ]]; then
  failures+=("there are uncommitted changes (git status is not clean)")
  { echo "=== your worktree"; git status --porcelain --untracked-files=normal -- . ':!**/bin/**' ':!**/obj/**' | head -n 20
    echo "Your work: commit it. A file a tool left in this session (?? and not yours to keep: proptest-regressions,"
    echo "a coverage report, a snapshot of a deliberate failure): remove it yourself, rm <path>. That is cleanup, inside"
    echo "or outside the surface, and needs nobody's permission. If it records a real failure, first keep that case as a test."
  } > "$log.tree"
  failed_logs+=("tree|$log.tree")
fi

# 3. The project's validations (ci/validate.sh: build, tests, lint). Only on task branches:
#    at close (spec/<ID>-close) mechanic only touches documentation.
#    A task whose surface the workspace's checks do not cover (a Spike's prototype outside it, 2.18.2) may name
#    its own: specs/<ID>/<TASK>.checks, a script the orchestrator writes. The gate runs it INSTEAD of
#    ci/validate.sh, so each cycle does not rebuild the whole workspace for a change that does not touch it
#    (Akashic_finance SP-001: Codex rebuilt GPUI on every cycle). CI still runs everything.
if [[ -n "$scope" && -f "${scope%.scope}.checks" ]]; then
  check checks "the task's checks (${scope%.scope}.checks)" limited bash "${scope%.scope}.checks" || true
elif [[ -n "$scope" && -f ci/validate.sh ]] && ! { python3 .claude/scripts/aes-preflight.py --check-hook >/dev/null 2>&1 &&
    [[ "$(python3 .claude/scripts/aes-preflight.py --mode 2>/dev/null)" == full ]]; }; then
  # Broken code stops here, with the role still at work, and not minutes later in CI. Only a full pre-push (2.25.0)
  # already runs the tests. The adapter's stack_task, if the project has one, tests just what the branch changes.
  # shellcheck source=/dev/null
  if ( set +u; source ci/stack.sh functions >/dev/null 2>&1; declare -F stack_task >/dev/null ); then
    # shellcheck disable=SC2016  # bash -c expands it
    check validate "the task's tests (stack_task in ci/stack.sh)" limited bash -c 'bash ci/stack-check.sh || exit 1
      set +u; source ci/stack.sh functions >/dev/null 2>&1; set -eo pipefail; stack_task "$1"' _ "$(bash .claude/scripts/aes-base.sh)" || true
  else
    check validate "the project's validations (ci/validate.sh)" limited bash ci/validate.sh || true
  fi
fi

if (( ${#failures[@]} > 0 )); then
  {
    echo "AES [$AES_ROLE]: you cannot finish yet. Failed: ${failures[*]}."
    echo "Fix it without touching protected tests or leaving the surface, or finish reporting BLOCKED with the cause."
    echo "A PENDING line is a label the human puts on the PR: it stops nobody here. Copy it into your report."
    # The guard's verdicts first (its FAIL lines), then the end of each failed check's own output.
    for fl in "${failed_logs[@]}"; do
      echo "--- ${fl%%|*} ---"
      grep -E '^(FAIL|WARN) ' "${fl#*|}" | head -n 20
      echo "(last lines)"; tail -n 25 "${fl#*|}"
      rm -f "${fl#*|}"
    done
  } >&2
  rm -f "$log"
  exit 2
fi
rm -f "$log"
finish_role || exit 2
exit 0
