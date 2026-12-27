#!/usr/bin/env bash
# shellcheck disable=SC2016,SC2001  # backticks are Markdown, not expansions; sed runs over multi-line text
# AES — The flow of PRs (2.20.0): the logic of .github/workflows/aes-flow.yml, as a script so that it can be
# tested (tests/flow/ in AES runs it against a simulated GitHub) and run again by the hourly sweep.
#
# The workflow runs dev's copy (ci/ is a protected path): a PR cannot change the rules that approve it.
#
# Commands:
#   head <N>                aes/verifier on the PR's head: "not a task", the PASS that still holds, or pending
#   approved <event> <N>…   an approval or a PASS (event: review | status | sync | sweep) → it merges, or boards
#                           the train; "sync" and "sweep" act only on PRs already approved and never comment twice
#   task <N>                a task with its PASS the flow approves (AES_APPROVALS="ends" in dev's .claude/aes.env)
#   who <N>                 who approves it: "flow: …" or "human: <why>" (reads only; the orchestrator asks before waiting)
#   brake                   dev's CI is red: automatic merge off on what only the flow approved
#   dev-green               dev's CI went green: with "ends", what waited for it goes on (a sweep)
#   plan <N>                a technical amendment (spec/ with only the plan) the flow approves (AES_AUTOMERGE_PLAN=1)
#   train-approve <N>       the train's PR: approved by the flow when every car is approved and nothing was by hand
#   t0 <N>                  a T0 (chore/ into dev) the flow may approve by itself (AES_AUTOMERGE_T0=1, 04 §10)
#   update <branch>         the branch moved: open PRs that overlap it are brought up to date, conflicts marked
#   train-build             the train (AES_TRAIN=1) builds itself when cars are ready and no train is open
#   train-cleanup           after a train lands: the cars' labels and branches
#   train-red <train PR>    the train's CI failed: says so on the train's PR and on each car, once per commit
#   sweep                   every open PR again: a lost event, a failed token, a car nobody took (hourly)
#
# Environment: GITHUB_REPOSITORY, GH_TOKEN (the workflow's own), APP_TOKEN (the agents' app; empty without it),
# QUEUE (true with GitHub's merge queue), TRAIN (1 = AES_TRAIN), T0 (1 = AES_AUTOMERGE_T0), PLAN (1 = AES_AUTOMERGE_PLAN),
# LANG_ (en|es),
# AES_APPROVALS="ends" in dev's .claude/aes.env (00 §8, 2.26.0): the human approves the two ends of an item, its contract
# (qa/) and its close, and the flow the rest: tasks with their PASS, the plan and T0. It turns T0 and PLAN on.
# SHARED_RE (files two PRs break together). Exit 0 always but for usage errors: the flow reports, never stops.
set -uo pipefail
# Outside GitHub Actions only "who": the rest would approve and merge with the gh session of whoever runs it (2.26.0).
if [[ "${1:-}" == who ]]; then GITHUB_REPOSITORY=${GITHUB_REPOSITORY:-$(git remote get-url origin 2>/dev/null | sed -nE 's#.*github\.com[:/]([^/]+/[^/]+)$#\1#p' | sed 's/\.git$//')}
elif [[ -n "${1:-}" && -z "${GITHUB_ACTIONS:-}" ]]; then echo "aes-flow.sh $1 runs in GitHub Actions (aes-flow.yml). Here: aes-flow.sh who <N>." >&2; exit 2; fi
REPO=${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}
APP_TOKEN=${APP_TOKEN:-}; QUEUE=${QUEUE:-false}; TRAIN=${TRAIN:-0}; T0=${T0:-0}; PLAN=${PLAN:-0}; LANG_=${LANG_:-en}
SHARED_RE=${SHARED_RE:-'(^|/)migrations?/|(^|/)(package-lock\.json|pnpm-lock\.yaml|yarn\.lock|Cargo\.lock|go\.sum|poetry\.lock|uv\.lock|Gemfile\.lock|composer\.lock)$|^ci/stack\.sh$'}
TRAIN_LABEL=aes:train
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
# From dev, never from the PR: what decides who approves is a protected file the human approved.
ENDS=0
if [[ "$(git show origin/dev:.claude/aes.env 2>/dev/null | sed -nE 's/^AES_APPROVALS="?([a-z]+)"?.*/\1/p' | tail -n1)" == ends ]]; then ENDS=1; T0=1; PLAN=1; fi

say() { if [[ $LANG_ == es ]]; then printf '%s' "$2"; else printf '%s' "$1"; fi; }
api() { gh api "repos/$REPO/$1" "${@:2}"; }
as_app() { GH_TOKEN=${APP_TOKEN:-$GH_TOKEN} "$@"; }
# A comment carries a marker; the same marker is not posted twice on a PR (the sweep runs every hour).
comment_once() {  # comment_once <N> <marker> <body>
  local mark="<!-- aes-flow:$2 -->"
  if api "issues/$1/comments?per_page=100" --jq '.[].body' 2>/dev/null | grep -F "$mark" >/dev/null; then return 0; fi   # not -q: it closes the pipe early, and with pipefail that is a "no"
  gh pr comment "$1" --body "$mark"$'\n'"$3" >/dev/null 2>&1 || true
}
# Anybody may review a PR of a public repository: only who works on it counts, and the flow (2.26.0).
OURS='[.[] | select(.user.login == "github-actions[bot]" or (.author_association | IN("OWNER", "MEMBER", "COLLABORATOR")))]'
approved() {  # the latest review of each reviewer: an approval and no "changes requested"
  api "pulls/$1/reviews?per_page=100" \
    --jq "$OURS | "'[group_by(.user.login)[] | map(select(.state != "COMMENTED")) | last | select(. != null) | .state] | (index("APPROVED") != null) and (index("CHANGES_REQUESTED") == null)'
}
verifier_of() { api "commits/$1/status" --jq '[.statuses[] | select(.context == "aes/verifier")][0].state // ""'; }
own_diff() {  # own_diff <from> <to> <base>: the PR's own changes are the same (ci/aes-own-diff.sh, dev's copy)
  [[ -s "$tmp/own-diff.sh" ]] || git show origin/dev:ci/aes-own-diff.sh > "$tmp/own-diff.sh" 2>/dev/null || return 1
  [[ -s "$tmp/own-diff.sh" ]] && bash "$tmp/own-diff.sh" "$@"
}
verified() {  # verified <N> <head> <base>: aes/verifier = success on the head, or on an earlier commit with the same own changes
  local pr=$1 head=$2 base=$3 sha st
  git fetch -q origin "pull/$pr/head" 2>/dev/null || true
  for sha in $(api "pulls/$pr/commits?per_page=100" --jq '.[].sha' | tac); do
    st=$(verifier_of "$sha")
    [[ -z "$st" ]] && continue
    [[ $st != success ]] && return 1          # the latest verdict is a FAIL
    [[ $sha == "$head" ]] && return 0
    own_diff "$sha" "$head" "origin/$base" && return 0
    return 1
  done
  return 1
}
pr_fields() {  # head ref base auto-merge-on labels(comma) state
  api "pulls/$1" --jq '"\(.head.sha) \(.head.ref) \(.base.ref) \(.auto_merge != null) \([.labels[].name] | join(",") | if . == "" then "-" else . end) \(.state)"'
}
open_train() { gh pr list --base dev --state open --json number,headRefName --jq '.[] | select(.headRefName | startswith("train/")) | .number' | head -n1; }

# The flow's own approvals (github-actions[bot]): taken back when the PR no longer qualifies.
flow_reviews() { api "pulls/$1/reviews?per_page=100" --jq '[.[] | select(.user.login == "github-actions[bot]" and .state == "APPROVED") | .id] | join(" ")'; }
dismiss_flow() {  # dismiss_flow <N> <message>
  local id
  for id in $(flow_reviews "$1"); do
    api "pulls/$1/reviews/$id/dismissals" -X PUT -f message="$2" --silent || true
    as_app gh pr merge "$1" --disable-auto >/dev/null 2>&1 || true
  done
}
flow_approve() {  # flow_approve <N> <body>: approves once; this token's review starts no workflow, so it lands here
  if [[ -z "$(flow_reviews "$1")" ]]; then
    if ! gh pr review "$1" --approve --body "$2" 2>"$tmp/review.err"; then
      echo "::warning::The flow could not approve #$1: $(head -c 200 "$tmp/review.err"). Turn on \"Allow GitHub Actions to create and approve pull requests\" (Settings → Actions → General), or approve it yourself."
      return 0
    fi
    echo "::notice::#$1: approved by the flow."
  fi
  [[ -n "${APPROVE_ONLY:-}" ]] || land "$1" sweep
}

# ---------- head: aes/verifier on a PR's head (06 §8) ----------
head_status() {
  local pr=$1 head ref base now sha st
  read -r head ref base _ < <(pr_fields "$pr")
  set_status() { api "statuses/$head" -f state="$1" -f context=aes/verifier -f description="$2" --silent && echo "#$pr: aes/verifier = $1: $2"; }
  if [[ $ref != task/* ]]; then
    [[ "$(verifier_of "$head")" == success ]] || set_status success "Not a task: no verifier (AES 06 §8)"
    return 0
  fi
  now=$(verifier_of "$head")
  [[ -n "$now" && "$now" != pending ]] && { echo "#$pr: aes/verifier on ${head:0:7} is already $now."; return 0; }
  git fetch -q origin "pull/$pr/head" "$base" 2>/dev/null || true
  for sha in $(api "pulls/$pr/commits?per_page=100" --jq '.[].sha' | tac); do
    [[ $sha == "$head" ]] && continue
    st=$(verifier_of "$sha")
    [[ -z "$st" || "$st" == pending ]] && continue
    if [[ $st == success ]] && own_diff "$sha" "$head" "origin/$base"; then
      set_status success "The PASS of ${sha:0:7} holds: only $base came in"; return 0
    fi
    [[ "$now" == pending ]] || set_status pending "New changes since the verification of ${sha:0:7}: waiting for the verifier"
    return 0
  done
  [[ "$now" == pending ]] || set_status pending "Waiting for the verifier's PASS (AES 06 §8)"
}

own_files() {  # own_files <branch>: what the PR changes since its merge base with dev
  git fetch -q origin "$1" dev 2>/dev/null || return 0
  git diff --name-only "$(git merge-base origin/dev "origin/$1")" "origin/$1" | sort -u
}
overlapping_waiting() {  # overlapping_waiting <N> <branch>: approved PRs into dev waiting to merge that overlap it
  local pr=$1 mine n ref theirs
  mine=$(own_files "$2")
  gh pr list --base dev --state open --json number,headRefName,autoMergeRequest \
    --jq ".[] | select(.number != $pr and .autoMergeRequest != null) | select(.headRefName | startswith(\"train/\") | not) | \"\(.number) \(.headRefName)\"" \
  | while read -r n ref; do
    theirs=$(own_files "$ref")
    [[ $ENDS == 1 && -n "$(owned_files <<< "$theirs")" ]] && continue   # it merges alone (land)
    if [[ -n "$(comm -12 <(echo "$mine") <(echo "$theirs") | sed '/^$/d')" ]] \
       || { grep -qE "$SHARED_RE" <<< "$mine" && grep -qE "$SHARED_RE" <<< "$theirs"; }; then echo "$n"; fi
  done | paste -sd' '
}
board() {  # board <N>: on the train (its own auto-merge off: the train merges it)
  local pr=$1
  as_app gh pr merge "$pr" --disable-auto >/dev/null 2>&1 || true
  gh label create "$TRAIN_LABEL" --color 0E8A16 --description "Approved: merges into dev with the next train (AES 07 §10.1)" --force >/dev/null 2>&1 || true
  gh pr edit "$pr" --add-label "$TRAIN_LABEL" >/dev/null
  comment_once "$pr" "boarded" "$(say "Approved: it boards the next **integration train** (label \`aes:train\`, AES 07 §10.1). The flow builds the train by itself when its cars are ready, and it merges into \`dev\` with one CI run: nobody needs to bring \`dev\` into this PR." "Aprobado: sube al próximo **tren de integración** (etiqueta \`aes:train\`, AES 07 §10.1). El flujo arma el tren solo cuando sus vagones están listos, y se integra a \`dev\` con una sola corrida de CI: nadie necesita traerle \`dev\` a este PR.")"
  echo "::notice::#$pr boarded the train."
}

# ---------- task: approved by the flow with its PASS (AES_APPROVALS="ends"; 00 §8, 06 §8, 2.26.0) ----------
# What the human would look at in the PR is checked here instead: the verifier's PASS on these very changes, its report
# on the PR, the task's specification in dev (the contract the human approved) and no protected path. The required
# checks (the guard, the tests, the audit) still decide the merge. Anything else is the human's, with the reason.
kind_files() { api "pulls/$1/files?per_page=100" --paginate --jq '.[].filename, (.[].previous_filename // empty)'; }
owned_files() { grep -E "$PROTECTED_RE" | grep -vE '^specs/[A-Z]+-[0-9]+/(plan\.md|TASK-[0-9]+[A-Za-z0-9-]*\.(md|scope))$' || true; }
task_why() {  # task_why <N> <ref> <base> <labels> → one reason per line it is the human's; empty = the flow may approve it
  local pr=$1 ref=$2 base=$3 labels=$4 item t files
  [[ ",$labels," == *",aes:human,"* ]] && echo "label aes:human"
  [[ $base == dev ]] || echo "it goes into $base, not dev"
  [[ "$(api "pulls/$pr" --jq '.head.repo.full_name // ""')" == "$REPO" ]] || echo "its branch is in another repository"
  if [[ $ref =~ ^task/([A-Z]+-[0-9]+)/(TASK-[0-9]+(\+TASK-[0-9]+)*)$ ]]; then
    item=${BASH_REMATCH[1]}
    git cat-file -e "origin/dev:specs/$item/$item.md" 2>/dev/null || echo "dev has no specs/$item/$item.md: its contract was never approved"
    for t in ${BASH_REMATCH[2]//+/ }; do
      git cat-file -e "origin/dev:specs/$item/$t.scope" 2>/dev/null || echo "dev has no specs/$item/$t.scope: nobody approved this task"
    done
  else echo "$ref is not a task's branch"; fi
  files=$(kind_files "$pr"); [[ -n "$files" ]] || echo "no files"
  grep -E "$PROTECTED_RE" <<< "$files" | head -n5 | sed 's/^/protected path: /'
}
has_report() {  # the verifier's report is on the PR, and says PASS
  api "issues/$1/comments?per_page=100" --paginate --jq '.[].body' 2>/dev/null \
    | grep -iE '(Result|Resultado|Proposed status|Estado propuesto|Verdict|Veredicto)[^[:alnum:]]{0,12}PASS([^[:alnum:]]|$)' >/dev/null
}
# What the labels aes:deps-approved and aes:budget-approved asked the human for (2.26.0). The guard already decided by
# itself, on dev's rules: here, the research of each new package that only the internet answers, and the label as a record.
packages() {  # packages <head> <ref>: the direct packages it brings that no contract declared, one per line
  local mb item files
  dev_guard && [[ -s "$tmp/ci/aes-deps.mjs" ]] && command -v node >/dev/null || return 0
  mb=$(git merge-base origin/dev "$1" 2>/dev/null) || return 0
  item=$(cut -d/ -f2 <<< "$2"); files=$(bash "$tmp/ci/aes-guard.sh" --deps-changed "$mb" "$1"); [[ -n "$files" ]] || return 0
  # What could not be read is said, never taken for "none".
  node "$tmp/ci/aes-deps.mjs" --json "$mb" "$1" "specs/$item/$item.md" <<< "$files" 2>/dev/null | jq -er "[${3:-.direct[] | select(.declared or .known or .idle | not) | .name}] | unique | join(\"\n\")" || echo "(its packages could not be read)"
}
unsearched() {  # unsearched <N> <head> <ref>: the ones without a row in the PR's description: | name@version | what for | what was found, with a link |
  local body name
  body=$(api "pulls/$1" --jq '.body // ""')
  packages "$2" "$3" | while read -r name; do
    [[ -n "$name" ]] || continue
    awk -F'|' -v n="$name" 'NF > 3 && /https?:\/\// { c = $2; gsub(/[`*[:space:]]+/, " ", c); sub(/^ /, "", c); if (index(c " ", n " ") == 1 || index(c, n "@") == 1) found = 1 } END { exit !found }' <<< "$body" || echo "$name"
  done
}
record_labels() {  # record_labels <N> <head> <ref>: put on by this workflow's token, which starts no CI; it decides nothing (label-approver.sh)
  local prod budget=0 t n mb labels=()
  [[ "$(api "commits/$2/check-runs?check_name=aes&per_page=20" --jq '[.check_runs[] | select(.status == "completed")] | sort_by(.id) | last | .conclusion // ""' 2>/dev/null)" == success ]] || return 0
  mb=$(git merge-base origin/dev "$2" 2>/dev/null) || return 0
  [[ -z "$(packages "$2" "$3" '.direct[] | select(.declared | not) | .name')" ]] || labels+=(aes:deps-approved)
  # shellcheck disable=SC2013  # one task per word
  for t in $(grep -oE 'TASK-[0-9]+' <<< "$3"); do n=$(task_budget origin/dev "specs/$(cut -d/ -f2 <<< "$3")/$t.md"); budget=$((budget + ${n:-0})); done
  read -r prod _ < <(bash "$tmp/ci/aes-guard.sh" --count "$mb" "$2" 2>/dev/null || echo 0)
  (( budget > 0 && prod * 100 > budget * 125 )) && labels+=(aes:budget-approved)
  for t in "${labels[@]}"; do
    gh label create "$t" --color C5DEF5 --description "Approved in this PR (AES 06 §8)" >/dev/null 2>&1 || true
    gh pr edit "$1" --add-label "$t" >/dev/null 2>&1 && echo "#$1: label $t, as a record."
  done
}
dev_ci() {  # dev_ci → success | failure | none | unknown: the last "aes" of dev that finished (a run in progress does not count)
  local sha r
  git fetch -q origin dev 2>/dev/null || true
  for sha in $(git rev-list --first-parent -n 8 origin/dev); do
    r=$(api "commits/$sha/check-runs?check_name=aes&per_page=20" \
      --jq '[.check_runs[] | select(.status == "completed" and (.conclusion | IN("success", "failure", "timed_out")))] | sort_by(.id) | last | .conclusion // ""' 2>/dev/null) || { echo unknown; return; }
    case $r in success) echo success; return ;; failure|timed_out) echo failure; return ;; esac
  done
  echo none
}
held_by_dev() {  # held_by_dev <ref>: dev is red, and this branch's CI did not run on what dev has now
  local st; st=$(dev_ci)
  [[ $st == success || $st == none ]] && return 1
  git fetch -q origin "$1" 2>/dev/null
  git merge-base --is-ancestor origin/dev "origin/$1" 2>/dev/null && return 1   # its own green CI already has dev: it is the fix, or not affected
  echo "$st"
}
task() {  # task <N> → 0 when it is approved now
  local pr=$1 head ref base labels state why st
  [[ $ENDS == 1 ]] || return 1
  read -r head ref base _ labels state < <(pr_fields "$pr")
  [[ $state == open && $ref == task/* ]] || return 1
  why=$(task_why "$pr" "$ref" "$base" "$labels")
  if [[ -n "$why" ]]; then
    dismiss_flow "$pr" "$(say "The human approves it now." "Ahora la aprueba el humano.")"
    echo "#$pr: the human approves it ($(paste -sd';' <<< "$why"))."
    comment_once "$pr" "task-human-${head:0:12}" "$(say "Not approved by the flow (\`AES_APPROVALS=ends\`): **you approve it**, because:" "No la aprueba el flujo (\`AES_APPROVALS=ends\`): **la apruebas tú**, porque:")"$'\n\n'"$(sed 's/^/- /' <<< "$why")"
    return 1
  fi
  verified "$pr" "$head" "$base" || { echo "#$pr: the flow approves it with the verifier's PASS."; return 1; }
  if ! has_report "$pr"; then
    echo "#$pr: a PASS without the verifier's report on the PR."
    comment_once "$pr" "task-report-${head:0:12}" "$(say "The verifier's PASS is recorded but its report is not on this PR, so the flow does not approve it: \`bash .claude/scripts/aes-verified.sh $pr --report <file>\`." "El PASS del verificador está registrado, pero su informe no está en este PR, así que el flujo no lo aprueba: \`bash .claude/scripts/aes-verified.sh $pr --report <archivo>\`.")"
    return 1
  fi
  why=$(unsearched "$pr" "$head" "$ref")
  if [[ -n "$why" ]]; then
    echo "#$pr: new packages nobody looked up on the internet: $(paste -sd' ' <<< "$why")."
    comment_once "$pr" "task-packages-${head:0:12}" "$(say "This task brings packages its contract did not declare, and the description of this PR does not say what was found about them: $(paste -sd' ' <<< "$why"). The orchestrator looks them up (skill \`aes-dependencies\`) and adds their rows; the flow goes on within the hour, or at once if \`aes-verified.sh\` runs again." "Esta tarea trae paquetes que su contrato no declaró, y la descripción de este PR no dice qué se encontró sobre ellos: $(paste -sd' ' <<< "$why"). El orquestador los busca (skill \`aes-dependencies\`) y añade sus filas; el flujo sigue en menos de una hora, o enseguida si se ejecuta otra vez \`aes-verified.sh\`.")"
    return 1
  fi
  if st=$(held_by_dev "$ref"); then
    echo "::warning::#$pr waits: dev's CI is $st."
    held_note "$pr" "$head"
    return 1
  fi
  record_labels "$pr" "$head" "$ref"
  APPROVE_ONLY=1 flow_approve "$pr" "$(say "Task with the verifier's PASS and its report on this PR: approved by the flow, it merges when CI is green (\`AES_APPROVALS=ends\`, AES 00 §8). You see it with the rest of the item at the demo. Label \`aes:human\` keeps a PR for you." "Tarea con el PASS del verificador y su informe en este PR: la aprueba el flujo y se combina cuando la CI esté en verde (\`AES_APPROVALS=ends\`, AES 00 §8). La ves con el resto del ítem en la demo. La etiqueta \`aes:human\` reserva un PR para ti.")"
  [[ "$(approved "$pr")" == true ]]
}
held_note() { comment_once "$1" "dev-red-${2:0:12}" "$(say "Ready, but \`dev\`'s CI is red (or could not be read), so the flow merges nothing on top of it. It goes on by itself when \`dev\` is green, or once this branch has \`dev\` and its CI is green." "Listo, pero la CI de \`dev\` está en rojo (o no se pudo leer), así que el flujo no combina nada encima. Sigue solo cuando \`dev\` esté en verde, o cuando esta rama tenga \`dev\` y su CI esté en verde.")"; }
brake() {  # dev is red: what only the flow approved waits (a human's approval still merges: it may be the fix)
  local n ref st
  [[ $ENDS == 1 ]] || return 0
  api "pulls?state=open&base=dev&per_page=100" --paginate --jq '.[] | select(.auto_merge != null) | "\(.number) \(.head.ref)"' \
  | while read -r n ref; do
    human_approved "$n" && continue
    st=$(held_by_dev "$ref") || continue
    as_app gh pr merge "$n" --disable-auto >/dev/null 2>&1 || true
    echo "::warning::#$n: automatic merge off, dev's CI is $st."
  done
}
human_approved() { [[ "$(api "pulls/$1/reviews?per_page=100" --jq "$OURS | "'[group_by(.user.login)[] | map(select(.state != "COMMENTED")) | last | select(. != null and .state == "APPROVED" and .user.login != "github-actions[bot]")] | length')" -gt 0 ]]; }

# ---------- who: who approves this PR, before anybody waits for it ----------
who() {
  local pr=$1 head ref base labels state why=""
  read -r head ref base _ labels state < <(pr_fields "$pr")
  case $base:$ref in
    dev:task/*)  if [[ $ENDS == 1 ]]; then why=$(task_why "$pr" "$ref" "$base" "$labels"); else why="every task is approved by the human (AES_APPROVALS is not \"ends\")"; fi ;;
    dev:chore/*) if [[ ",$labels," == *",aes:human,"* ]]; then why="label aes:human"; elif [[ $T0 == 1 ]]; then why=$(t0_why "$pr" "$ref" "$head"); else why="AES_AUTOMERGE_T0 is off"; fi ;;
    dev:spec/*)  if [[ $PLAN == 1 ]]; then why=$(plan_why "$pr" "$ref" "$labels"); else why="AES_AUTOMERGE_PLAN is off"; fi ;;
    dev:qa/*)    why="the contract: the story, its criteria and its tests" ;;
    dev:train/*) echo "flow: the train, if every resolution was automatic"; return 0 ;;
    *)           why="it goes into $base" ;;
  esac
  if [[ -n "$why" ]]; then echo "human: $(paste -sd';' <<< "$why" | sed 's/;/; /g')"; else echo "flow: it merges by itself with its checks$([[ $ref == task/* ]] && echo " and the verifier's PASS")"
    if [[ $ref == task/* ]]; then git fetch -q origin "pull/$pr/head" dev 2>/dev/null; why=$(unsearched "$pr" "$head" "$ref"); [[ -z "$why" ]] || echo "missing in its description, what was found about: $(paste -sd' ' <<< "$why") (skill aes-dependencies)"; fi
  fi
}

# ---------- land: an approved PR (a task with its PASS) merges, or boards the train ----------
land() {  # land <N> <event>
  local pr=$1 event=$2 head ref base auto labels state ride others ok try partners p
  read -r head ref base auto labels state < <(pr_fields "$pr")
  [[ $state == open ]] || { echo "#$pr: $state."; return 0; }
  # A task that only the flow approved is looked at again each time: a label aes:human, a red dev, a file that came in.
  if [[ $ENDS == 1 && $ref == task/* ]] && ! human_approved "$pr"; then
    task "$pr" || { echo "#$pr: not approved yet."; return 0; }
  elif [[ "$(approved "$pr")" != true ]]; then echo "#$pr: not approved yet."; return 0; fi
  # A red dev holds whatever only the flow approved: a T0, an amendment, a train too (a task looked at it above).
  if [[ $ENDS == 1 && $base == dev && $ref != task/* ]] && ! human_approved "$pr" && others=$(held_by_dev "$ref"); then
    echo "::warning::#$pr waits: dev's CI is $others."; held_note "$pr" "$head"; return 0
  fi
  if [[ $ref == task/* ]] && ! verified "$pr" "$head" "$base"; then
    echo "#$pr: approved, waiting for the verifier's PASS (aes/verifier)."
    [[ $event == review ]] && comment_once "$pr" "wait-pass-${head:0:12}" "$(say "Approved. This is a task: it merges by itself once the verifier's PASS is recorded (\`aes/verifier\`, AES 06 §8)." "Aprobado. Es una tarea: se combina sola cuando quede registrado el PASS del verificador (\`aes/verifier\`, AES 06 §8).")"
    return 0
  fi
  if [[ -z "$APP_TOKEN" ]]; then
    echo "#$pr: ready, but there is no app token: it is not merged here."
    comment_once "$pr" "no-app-${head:0:12}" "$(say "Ready to merge. Automatic merge needs the agents' app in CI (\`AES_APP_ID\` and \`AES_APP_PRIVATE_KEY\`; \`aes-flow-setup.sh\` sets them): merge it yourself once \`aes\` is green. The flow tries again every hour." "Listo para combinar. El merge automático necesita la app de los agentes en la CI (\`AES_APP_ID\` y \`AES_APP_PRIVATE_KEY\`; los configura \`aes-flow-setup.sh\`): combínalo tú cuando \`aes\` esté en verde. El flujo lo reintenta cada hora.")"
    return 0
  fi
  [[ ",$labels," == *",$TRAIN_LABEL,"* ]] && { echo "#$pr: on board (the train integrates it)."; return 0; }
  # Set aside from a train (a conflict, workflows) or dropped (red CI) at this very commit: it waits for a new commit,
  # or for the human. Otherwise the next sweep would board it again, approved as it still is.
  if api "issues/$pr/comments?per_page=100" --jq '.[].body' 2>/dev/null | grep -E "<!-- aes-flow:train-(conflict|workflows|dropped)-${head:0:12} -->" >/dev/null; then
    echo "#$pr: set aside from the train at ${head:0:7}: it waits for a new commit (or the human)."; return 0
  fi
  # The train (AES_TRAIN=1): an approved PR into dev boards. Alone (2.18.2): no other car and no open train, so it
  # merges as without the train.
  ride=$TRAIN
  # With "ends", a PR with files of the human (the contract, a close) merges alone: on board, GitHub would ask them to
  # approve the train too. If an open train touches the same files, it waits for it to land.
  if [[ $ENDS == 1 && $ride == 1 && $base == dev && $ref != train/* && -n "$(kind_files "$pr" | owned_files)" ]]; then
    ride=0; others=$(open_train)
    if [[ -n "$others" && -n "$(comm -12 <(own_files "$ref") <(own_files "$(api "pulls/$others" --jq .head.ref)") | sed '/^$/d')" ]]; then
      echo "#$pr: the train #$others touches the same files: it merges after it lands."; return 0
    fi
  fi
  if [[ $ride == 1 && $base == dev && $ref != train/* ]]; then
    others=$(gh pr list --base dev --state open --json number,headRefName,labels \
      --jq "[.[] | select(.number != $pr) | select((.headRefName | startswith(\"train/\")) or ([.labels[].name] | index(\"$TRAIN_LABEL\") != null))] | length")
    if [[ $others == 0 ]]; then
      # 2.20.0: the train forms when it saves work. Another approved PR already waiting to merge that touches the
      # same files (or both a shared one: migrations, lockfiles) boards with this one, and the train resolves the
      # overlap with one CI; a disjoint PR merges by itself, as without the train.
      partners=$(overlapping_waiting "$pr" "$ref")
      if [[ -z "$partners" ]]; then echo "#$pr: no other PR on board, no open train and no waiting PR it overlaps: it merges by itself."; ride=0
      else
        for p in $partners; do board "$p"; done
        echo "#$pr overlaps the waiting PR(s) #${partners// / #}: they board the train together."
      fi
    fi
  fi
  if [[ $ride == 1 && $base == dev && $ref != train/* ]]; then board "$pr"; return 0; fi
  if [[ $auto == true ]]; then echo "#$pr: automatic merge already on."; return 0; fi
  # dev takes merge commits (07 §4). The head can move while this runs (another PR merged and this one is being
  # brought up to date, aes-todo #96): then try again on the new head.
  local args; if [[ $QUEUE == true ]]; then args=(--auto); else args=(--auto --merge); fi
  ok=""
  for try in 1 2 3 4 5; do
    if as_app gh pr merge "$pr" "${args[@]}" 2>"$tmp/merge.err"; then ok=auto; break; fi
    # What it needs is already green: GitHub refuses "auto" ("clean status", or "unstable status" while a check that is
    # not required still runs, as this one: a PR approved just as its CI ended waited an hour, 2.26.0), so it merges now.
    # GitHub still refuses if a required check is missing.
    if grep -qiE '(clean|unstable) status' "$tmp/merge.err" && [[ $QUEUE != true ]] && as_app gh pr merge "$pr" --merge 2>"$tmp/merge.err"; then ok=now; break; fi
    grep -qiE 'out of date|was modified|head branch|base branch' "$tmp/merge.err" || break
    echo "#$pr: the branch moved while merging ($(head -c 120 "$tmp/merge.err")); trying again in ${FLOW_RETRY_SLEEP:-20} s ($try/5)."
    sleep "${FLOW_RETRY_SLEEP:-20}"
  done
  case $ok in
    auto) echo "::notice::#$pr: automatic merge on ($([[ $QUEUE == true ]] && echo 'joins the merge queue' || echo "merges into $base when aes is green"))." ;;
    now)  echo "::notice::#$pr was ready: merged now." ;;
    *)    echo "::warning::#$pr: automatic merge could not be turned on: $(head -c 300 "$tmp/merge.err")"
          comment_once "$pr" "merge-failed-${head:0:12}" "$(say "Ready, but automatic merge could not be turned on: \`$(head -c 300 "$tmp/merge.err")\`. The flow tries again every hour; or merge it yourself once \`aes\` is green." "Listo, pero no se pudo activar el merge automático: \`$(head -c 300 "$tmp/merge.err")\`. El flujo lo reintenta cada hora; o combínalo tú cuando \`aes\` esté en verde.")" ;;
  esac
}

# ---------- t0: a maintenance PR the flow approves by itself (AES_AUTOMERGE_T0=1; 04 §10, 00 §8) ----------
# A T0 has no behaviour. The flow approves a chore/ PR into dev only when the diff shows it:
#   no protected path (an AES update changes them: the human who runs aes-update.sh approves it there), no manifest (a lockfile alone is fine: an update within the declared
#   ranges), no migration, and no production or test line by the guard's count (docs and lockfiles count for
#   neither). Label aes:human keeps a PR for the human. A later commit that breaks a rule takes the approval back.
PROTECTED_RE='^(tests/acceptance/|specs/|ci/|\.github/|\.claude/|\.codex/|\.agents/|\.opencode/|\.opencodereview/|docs/ci/|opencode\.json$|AGENTS\.md$|CLAUDE\.md$)'
LOCK_RE='(^|/)(package-lock\.json|pnpm-lock\.yaml|yarn\.lock|poetry\.lock|uv\.lock|Cargo\.lock|go\.sum|packages\.lock\.json|composer\.lock|Gemfile\.lock)$'
dev_guard() {  # dev's copy of the guard, in $tmp/ci
  [[ -d "$tmp/ci" ]] || { mkdir -p "$tmp/ci" && git archive origin/dev ci 2>/dev/null | tar -x -C "$tmp"; }
  [[ -s "$tmp/ci/aes-guard.sh" ]]
}
t0_why() {  # t0_why <N> <ref> <head> → one reason per line it is not a T0 the flow may approve; empty = it is
  local pr=$1 ref=$2 head=$3 files mb prod tests deps rc=0
  files=$(api "pulls/$pr/files?per_page=100" --paginate --jq '.[].filename')
  [[ -n "$files" ]] || { echo "no files"; return; }
  # An AES update (chore/aes-…) changes the protected paths, which only the human approves (CODEOWNERS): the
  # aes-update.sh that the human runs approves it with their gh (2.20.0). Here it falls under the rules below.
  grep -E "$PROTECTED_RE" <<< "$files" | head -n5 | sed 's/^/protected path: /'
  grep -E '(^|/)migrations?/' <<< "$files" | head -n3 | sed 's/^/migration: /'
  dev_guard || { echo "dev has no ci/aes-guard.sh to count the lines"; return; }
  deps=$(sed -nE "s/^DEPS_RE='(.*)'$/\1/p" "$tmp/ci/aes-guard.sh" | head -n1)
  git fetch -q origin "pull/$pr/head" dev 2>/dev/null || true
  mb=$(git merge-base origin/dev "$head" 2>/dev/null) || { echo "its commits could not be read"; return; }
  [[ -n "$deps" ]] && grep -E "$deps" <<< "$files" | grep -vE "$LOCK_RE" | head -n3 | sed 's/^/manifest: /'
  # With "ends" (2.26.0), the versions a lockfile brings by itself are looked up too (aes-vet.mjs).
  if [[ $ENDS == 1 && -s "$tmp/ci/aes-vet.mjs" ]] && command -v node >/dev/null; then
    files=$(bash "$tmp/ci/aes-guard.sh" --deps-changed "$mb" "$head")
    if [[ -n "$files" ]]; then
      deps=$(node "$tmp/ci/aes-vet.mjs" "$mb" "$head" <<< "$files" 2>&1) || rc=$?
      (( rc == 0 )) || grep -v '^note: ' <<< "$deps" | head -n5 | sed 's/^/packages: /'
    fi
  fi
  read -r prod tests < <(bash "$tmp/ci/aes-guard.sh" --count "$mb" "$head" 2>/dev/null || echo "? ?")
  [[ $prod == 0 && $tests == 0 ]] || echo "code: $prod production, $tests test lines"
}
t0() {
  local pr=$1 head ref base labels state why mine id
  [[ $T0 == 1 ]] || { echo "#$pr: AES_AUTOMERGE_T0 is off: the human approves T0."; return 0; }
  read -r head ref base _ labels state < <(pr_fields "$pr")
  [[ $state == open && $base == dev && $ref == chore/* ]] || return 0
  why=""
  [[ ",$labels," == *",aes:human,"* ]] && why="label aes:human"
  [[ -n "$why" ]] || why=$(t0_why "$pr" "$ref" "$head")
  if [[ -n "$why" ]]; then
    dismiss_flow "$pr" "$(say "It is no longer a T0 the flow may approve: the human reviews it." "Ya no es un T0 que el flujo pueda aprobar: lo revisa el humano.")"
    echo "#$pr: the human approves it ($(paste -sd';' <<< "$why"))."
    comment_once "$pr" "t0-human-${head:0:12}" "$(say "Not approved by the flow (AES_AUTOMERGE_T0): **you approve it**, because:" "No lo aprueba el flujo (AES_AUTOMERGE_T0): **lo apruebas tú**, porque:")"$'\n\n'"$(sed 's/^/- /' <<< "$why")"
    return 0
  fi
  flow_approve "$pr" "$(say "T0 with no behaviour (no code, no manifest, no protected path): approved by the flow, it merges when CI is green (\`AES_AUTOMERGE_T0=1\`, AES 04 §10). A revert or an escaped defect turns this off (\`aes-trust.mjs\`)." "T0 sin comportamiento (sin código, sin manifiestos, sin rutas protegidas): lo aprueba el flujo y se combina cuando la CI esté en verde (\`AES_AUTOMERGE_T0=1\`, AES 04 §10). Un revert o un defecto escapado lo apaga (\`aes-trust.mjs\`).")"
}

# ---------- plan: a technical amendment, approved by the flow (2.11.0, AES_AUTOMERGE_PLAN=1) ----------
# A spec/ PR into dev that changes only an item's technical plan (plan.md, TASK-*.md, *.scope). The story, its
# criteria, the acceptance tests and the .verify are still the human's.
plan_why() {  # plan_why <N> <ref> <labels> → one reason per line it is the human's; empty = only the technical plan, within what they approved
  local pr=$1 files other item f line old new head first c
  [[ ",$3," == *",aes:human,"* ]] && { echo "label aes:human"; return; }
  [[ $2 == *-close ]] && { echo "the close: the human accepts the demo"; return; }
  files=$(kind_files "$pr")
  [[ -n "$files" ]] || { echo "no files"; return; }
  other=$(grep -vE '^specs/[A-Z]+-[0-9]+/(plan\.md|TASK-[0-9]+[A-Za-z0-9-]*\.(md|scope))$' <<< "$files" || true)
  [[ -z "$other" ]] || { echo "more than the technical plan: $(head -n3 <<< "$other" | paste -sd' ')"; return; }
  [[ $ENDS == 1 ]] || return 0
  # Without anybody reading the task's PR either, the plan is no way around what the human approved: the item's total
  # production budget does not grow, and no task loses its track or the proof it must show.
  head=$(api "pulls/$pr" --jq .head.sha); git fetch -q origin "pull/$pr/head" dev 2>/dev/null || true
  while IFS= read -r item; do
    old=$(plan_budget origin/dev "$item"); new=$(plan_budget "$head" "$item")
    # Nothing to amend (2.26.0): an item whose contract nobody approved, or a closed one, does not start here.
    if ! grep -qE '/TASK-[^/]*\.md$' <<< "$(git ls-tree --name-only origin/dev "specs/$item/" 2>/dev/null)" || ! git cat-file -e "origin/dev:specs/$item/$item.md" 2>/dev/null; then echo "$item: dev has no approved tasks to amend (a new item starts with its contract, qa/$item)"
    elif (( new > old )); then
      # The guard's own margin (25 %), measured from the contract they approved: small amendments cannot add up past it.
      # Its tasks may reach dev after its story: the first commit that has a budget.
      first=0; for c in $(git log --reverse --first-parent --diff-merges=first-parent --format=%H origin/dev -- "specs/$item/" 2>/dev/null); do
        first=$(plan_budget "$c" "$item"); (( first > 0 )) && break
      done
      # A task that turned out bigger may be split without them (2.26.0), up to double: only new tasks bring budget then,
      # because a bigger budget for a task that exists would skip the programmer's review of it (the guard's Budget-Review).
      (( new * 100 <= first * 125 )) || { (( new <= 2 * first )) && [[ -z "$(raised "$head" "$item")" ]]; } || echo "$item: the production budget goes from $old to $new (its contract said $first)"
    fi
  done < <(cut -d/ -f2 <<< "$files" | sort -u)
  while IFS= read -r f; do
    [[ $f == */TASK-*.md ]] || continue
    git cat-file -e "$head:$f" 2>/dev/null || continue
    # Without a budget the guard has no limit to check.
    [[ -n "$(task_budget "$head" "$f")" ]] || { git cat-file -e "origin/dev:$f" 2>/dev/null && [[ -z "$(task_budget origin/dev "$f")" ]]; } || echo "$f has no production budget"
    git cat-file -e "origin/dev:$f" 2>/dev/null || continue
    for line in 'Track' 'Proof|Prueba exigida'; do
      old=$(git show "origin/dev:$f" | grep -m1 -E "^[-* ]*\*\*($line):?\*\*"); new=$(git show "$head:$f" | grep -m1 -E "^[-* ]*\*\*($line):?\*\*")
      [[ -z "$old" || "$old" == "$new" ]] || echo "$f changes its ${line%%|*}"
    done
  done <<< "$files"
}
task_budget() { dev_guard && bash "$tmp/ci/aes-guard.sh" --budget "$1" "$2" 2>/dev/null; }   # task_budget <ref> <file>: read as the guard reads it
raised() {  # raised <ref> <item>: tasks of dev whose own budget is bigger there
  local f a b
  for f in $(git ls-tree --name-only origin/dev "specs/$2/" 2>/dev/null | grep -E '/TASK-[^/]*\.md$'); do
    a=$(task_budget origin/dev "$f"); b=$(task_budget "$1" "$f")
    (( ${b:-0} > ${a:-0} )) && echo "$f"
  done
}
plan_budget() {  # plan_budget <ref> <item>: the production budgets of its tasks, added up
  local f n total=0
  for f in $(git ls-tree --name-only "$1" "specs/$2/" 2>/dev/null | grep -E '/TASK-[^/]*\.md$'); do
    n=$(task_budget "$1" "$f")
    total=$((total + ${n:-0}))
  done
  echo "$total"
}
plan() {
  local pr=$1 ref base labels state why
  [[ $PLAN == 1 ]] || return 0
  read -r _ ref base _ labels state < <(pr_fields "$pr")
  [[ $state == open && $base == dev && $ref == spec/* ]] || return 0
  why=$(plan_why "$pr" "$ref" "$labels")
  if [[ -n "$why" ]]; then
    dismiss_flow "$pr" "It now changes more than the technical plan: the human reviews it."
    echo "#$pr: the human reviews it ($(paste -sd';' <<< "$why"))."
    return 0
  fi
  flow_approve "$pr" "$(say "Technical amendment (the plan only: \`plan.md\`, \`TASK-*\`, \`.scope\`): approved by the flow, it merges when CI is green (\`AES_AUTOMERGE_PLAN=1\`). The story, the criteria and the tests are still yours." "Enmienda técnica (solo el plan: \`plan.md\`, \`TASK-*\`, \`.scope\`): la aprueba el flujo y se integra cuando la CI esté en verde (\`AES_AUTOMERGE_PLAN=1\`). La historia, los criterios y las pruebas siguen siendo tuyos.")"
}

# ---------- train-approve: the train's PR (2.18.0) ----------
# Approved by the flow when every merge commit in it is a boarded, approved PR at the same head (a task with its
# PASS) and the only resolutions were automatic (the backlog, the append-only lists). Otherwise the human's.
train_approve() {
  local pr=$1 ref union_re auto_re base why=() m subj car n head state cbase cref v t byhand
  [[ $TRAIN == 1 ]] || return 0
  read -r _ ref base _ _ state < <(pr_fields "$pr")
  [[ $state == open && $base == dev && $ref == train/* ]] || return 0
  git fetch -q origin dev "$ref" 2>/dev/null
  union_re=$(git show origin/dev:.claude/aes.env 2>/dev/null | sed -nE 's/^AES_UNION_RE="?([^"]*)"?.*/\1/p' | tail -n1)
  auto_re="^docs/backlog\.md$|${union_re:-^(specs/active-stories\.txt|docs/(harness-findings|feature-map)\.md)$}"
  base=$(git merge-base origin/dev "origin/$ref")
  [[ -z "$(git rev-list --first-parent --no-merges "$base..origin/$ref")" ]] || why+=("commits that are not a car's merge")
  for m in $(git rev-list --first-parent --merges "$base..origin/$ref"); do
    subj=$(git log -1 --format=%s "$m")
    if [[ ! $subj =~ ^aes-train:\ ([^ ]+)\ \(#([0-9]+)\)$ ]]; then why+=("${m:0:7} is not a car"); continue; fi
    car=${BASH_REMATCH[1]}; n=${BASH_REMATCH[2]}
    read -r head cref cbase _ _ state < <(pr_fields "$n")
    [[ $state == open && $cbase == dev && $cref == "$car" ]] || { why+=("#$n is not an open PR of $car into dev"); continue; }
    [[ "$(approved "$n")" == true ]] || why+=("#$n is not approved")
    [[ $head == "$(git rev-parse "$m^2")" ]] || why+=("#$n moved after the train was built")
    if [[ $car == task/* ]]; then v=$(verifier_of "$head"); [[ $v == success ]] || why+=("#$n has no verifier PASS on its head"); fi
    t=$(git merge-tree --write-tree "$m^1" "$m^2" | head -n1)
    byhand=$(git diff --name-only "$t" "$m" | { grep -vE "$auto_re" || true; } | paste -sd' ')
    [[ -z $byhand ]] || why+=("#$n resolved by hand: $byhand")
  done
  if (( ${#why[@]} )); then
    dismiss_flow "$pr" "The train changed: the human reviews it."
    comment_once "$pr" "train-human-$(git rev-parse --short=12 "origin/$ref")" "$(say "This train needs **your approval** (the flow approves only trains of approved cars with automatic resolutions):" "Este tren necesita **tu aprobación** (el flujo solo aprueba trenes de vagones aprobados con resoluciones automáticas):")"$'\n\n'"$(printf -- '- %s\n' "${why[@]}")"
    echo "::notice::#$pr: the human approves it ($(printf '%s; ' "${why[@]}"))."
    return 0
  fi
  flow_approve "$pr" "$(say "Train of approved PRs, with automatic resolutions only: approved by the flow; it merges when CI is green (AES 07 §10.1)." "Tren de PR aprobados, solo con resoluciones automáticas: lo aprueba el flujo; se combina cuando la CI esté en verde (AES 07 §10.1).")"
}

# A PR stacked on another ("Depends on: #N", 04 §5) has a red check until #N merges, and only a new commit runs its
# CI again (2.25.0). Prints the first dependency that is merged and that the PR's branch does not have yet.
landed_dependency() {  # landed_dependency <N> <target> <branch>
  local dep merged sha first
  # The oldest commit of the target that the branch lacks: what landed before it, the branch's CI already knew.
  first=$(git rev-list --first-parent "origin/$2" "^origin/$3" | tail -n 1); [[ -n "$first" ]] || return 0
  for dep in $(api "pulls/$1" --jq '.body // ""' | tr -d '\r' | grep -iE '^[[:space:]]*[-*]?[[:space:]]*\**(depends on|depende de)\**:' | grep -oE '#[0-9]+' | tr -d '#' | sort -u); do
    read -r merged sha < <(api "pulls/$dep" --jq '"\(.merged) \(.head.sha)"' 2>/dev/null) || continue
    [[ "$merged" == true ]] && git merge-base --is-ancestor "$sha" "origin/$2" 2>/dev/null \
      && ! git merge-base --is-ancestor "$sha" "$first^1" 2>/dev/null && { echo "$dep"; return 0; }
  done
  return 0
}

# ---------- update: the branch moved → open PRs that overlap it up to date, conflicts marked ----------
update() {
  local branch=$1 n head labels out rc files list body id mb mine theirs overlap dep mark='<!-- aes-conflict -->'
  gh label create aes:conflict --color B60205 --description "The PR conflicts with its target: its orchestrator resolves it" --force >/dev/null 2>&1 || true
  gh pr list --base "$branch" --state open --json number,headRefName,labels --jq '.[] | "\(.number) \(.headRefName) \([.labels[].name] | join(",") | if . == "" then "-" else . end)"' \
  | while read -r n head labels; do
    # With the train, a car on board is integrated by the train: neither marked nor updated here (2.20.0: only the
    # cars; before, every PR, so a PR not yet approved or merging alone was never marked nor updated).
    if [[ $TRAIN == 1 && $branch == dev && ( ",$labels," == *",$TRAIN_LABEL,"* ) ]]; then echo "#$n ($head): on board: the train integrates it."; continue; fi
    [[ $head == train/* ]] && continue
    git fetch -q origin "$head" 2>/dev/null || { echo "#$n: its branch could not be fetched."; continue; }
    out=$(git merge-tree --write-tree --name-only --no-messages "origin/$branch" "origin/$head" 2>/dev/null) && rc=0 || rc=$?
    (( rc > 1 )) && { echo "#$n: merge-tree could not compare it with $branch."; continue; }
    if (( rc == 1 )); then
      files=$(tail -n +2 <<< "$out" | sed '/^$/d' | sort -u)
      list=$(sed 's/^/- `/; s/$/`/' <<< "$files")
      body="$mark"$'\n'"$(say "### AES · this PR conflicts with \`$branch\`" "### AES · este PR choca con \`$branch\`")"$'\n\n'"$list"$'\n\n'"$(say "Its orchestrator runs \`bash .claude/scripts/aes-sync.sh $head\`: it brings \`$branch\` in and resolves by itself the backlog (row by row) and the lists every item appends to; whatever is left goes to its owner, in the item's worktree. Until then it does not merge." "Su orquestador corre \`bash .claude/scripts/aes-sync.sh $head\`: trae \`$branch\` y resuelve solo el backlog (fila por fila) y las listas a las que cada elemento agrega; lo que quede va a su dueño, en el worktree del elemento. Hasta entonces no se combina.")"
      gh issue edit "$n" --add-label aes:conflict >/dev/null 2>&1 || true
      id=$(api "issues/$n/comments?per_page=100" --jq ".[] | select(.body | startswith(\"$mark\")) | .id" | head -n1)
      if [[ -n "$id" ]]; then api "issues/comments/$id" -X PATCH -f body="$body" --silent
      else gh pr comment "$n" --body "$body" >/dev/null; fi
      echo "#$n ($head): conflicts with $branch: $(tr '\n' ' ' <<< "$files")"
      continue
    fi
    if [[ ",$labels," == *",aes:conflict,"* ]]; then gh issue edit "$n" --remove-label aes:conflict >/dev/null 2>&1 || true; echo "#$n: no conflict any more."; fi
    [[ $QUEUE == true ]] && continue
    git merge-base --is-ancestor "origin/$branch" "origin/$head" && continue
    # Only when its own files overlap what reached the branch, or both touch a shared file (2.7.1).
    mb=$(git merge-base "origin/$branch" "origin/$head")
    mine=$(git diff --name-only "$mb" "origin/$head" | sort -u)
    theirs=$(git diff --name-only "$mb" "origin/$branch" | sort -u)
    overlap=$(comm -12 <(echo "$mine") <(echo "$theirs") | sed '/^$/d')
    if [[ -z "$overlap" ]] && grep -qE "$SHARED_RE" <<< "$mine" && grep -qE "$SHARED_RE" <<< "$theirs"; then
      overlap="(shared) $(grep -E "$SHARED_RE" <<< "$theirs" | head -n3 | tr '\n' ' ')"
    fi
    if [[ -z "$overlap" ]]; then dep=$(landed_dependency "$n" "$branch" "$head"); [[ -n "$dep" ]] && overlap="#$dep, which it depends on"; fi
    if [[ -z "$overlap" ]]; then echo "#$n ($head): behind $branch, with disjoint files: not updated, its CI holds."; continue; fi
    echo "#$n ($head): overlaps what reached $branch ($(head -n3 <<< "$overlap" | tr '\n' ' ')): updating."
    if [[ -z "$APP_TOKEN" ]]; then echo "#$n is behind $branch (without the app's token it is not updated here)."; continue; fi
    if as_app gh api -X PUT "repos/$REPO/pulls/$n/update-branch" --silent 2>"$tmp/update.err"; then
      echo "#$n ($head): brought up to date with $branch."
    else
      echo "::warning::#$n could not be updated: $(cat "$tmp/update.err")"
      comment_once "$n" "update-failed-$(git rev-parse --short=12 "origin/$branch")" "$(say "AES could not bring this PR up to date with \`$branch\` (\`$(head -c 200 "$tmp/update.err")\`; usually a workflow changed in \`$branch\`): use GitHub's **Update branch** button." "AES no pudo poner este PR al día con \`$branch\` (\`$(head -c 200 "$tmp/update.err")\`; por lo general cambió un workflow en \`$branch\`): usa el botón **Update branch** de GitHub.")"
    fi
  done
}

# ---------- The train drives itself (2.20.0; 07 §10.1) ----------
# Before, a boarded PR waited until someone ran `aes-train.sh build`: the train stopped whenever nobody did.
# Now the flow builds it whenever cars are ready and no train is open (after a boarding, a car's green CI or
# PASS, a landing, and every hour). A car that conflicts with the others in what no tool resolves, or that
# changes workflows (the app may not push them), is set aside with a comment and the label aes:conflict.
train_build() {
  local t boarded rc out n tried=0 exclude="" files wf
  [[ $TRAIN == 1 ]] || return 0
  [[ -n "$APP_TOKEN" ]] || { echo "train: no app token, the train is built by hand (aes-train.sh build)."; return 0; }
  t=$(open_train); [[ -n $t ]] && { echo "train: PR #$t is open: the next one waits for it."; return 0; }
  boarded=$(gh pr list --base dev --state open --label "$TRAIN_LABEL" --json number,headRefName --jq '.[] | select(.headRefName | startswith("train/") | not) | "\(.number) \(.headRefName)"')
  [[ -n "$boarded" ]] || { echo "train: no PR on board."; return 0; }
  # Cars that change workflows: the app cannot push them in a train.
  while read -r n ref; do
    git fetch -q origin "$ref" 2>/dev/null || continue
    wf=$(git diff --name-only "$(git merge-base origin/dev "origin/$ref")" "origin/$ref" -- .github/workflows | head -n3 | paste -sd' ')
    [[ -z "$wf" ]] && continue
    exclude+="$n,"
    set_aside "$n" "workflows" "$(say "This car changes workflows (\`$wf\`) and the agents' app may not push them in a train: **merge it yourself** (it is approved), and the train goes on without it." "Este vagón cambia workflows (\`$wf\`) y la app de los agentes no puede subirlos en un tren: **combínalo tú** (está aprobado), y el tren sigue sin él.")"
  done <<< "$boarded"
  # One car left (the rest set aside): a train of one is just a merge.
  boarded=$(gh pr list --base dev --state open --label "$TRAIN_LABEL" --json number,headRefName --jq '.[] | select(.headRefName | startswith("train/") | not) | .number')
  if [[ $(grep -c . <<< "$boarded") == 1 ]]; then
    gh pr edit "$boarded" --remove-label "$TRAIN_LABEL" >/dev/null 2>&1 || true
    echo "train: only #$boarded is on board: it merges by itself."
    land "$boarded" sweep; return 0
  fi
  [[ -n "$boarded" ]] || return 0
  git config user.name "aes-flow[bot]"; git config user.email "aes-flow@users.noreply.github.com"
  # Pushes with the app's token start the train's CI (the workflow's own token would not).
  [[ "$(git remote get-url origin)" == https://github.com/* ]] && git remote set-url origin "https://x-access-token:${APP_TOKEN}@github.com/$REPO.git"
  while (( tried < 6 )); do
    tried=$((tried + 1))
    out=$(GH_TOKEN=$APP_TOKEN bash .claude/scripts/aes-train.sh build ${exclude:+--exclude "${exclude%,}"} 2>&1); rc=$?
    echo "$out" | sed 's/^/train: /'
    case $rc in
      0) return 0 ;;
      1) return 0 ;;   # nothing ready yet: a car's CI, approval or PASS
      3) n=$(awk '$1 == "car" && $5 == "current" {print $2}' .aes/train/state 2>/dev/null)
         files=$(cut -f1 .aes/train/scope 2>/dev/null | head -n8 | sed 's/^/- `/; s/$/`/')
         bash .claude/scripts/aes-train.sh abandon >/dev/null 2>&1
         [[ -n $n ]] || { echo "::warning::train: stopped on a conflict, and the car could not be told."; return 0; }
         exclude+="$n,"
         set_aside "$n" "conflict" "$(say "This car conflicts with other cars of the train in files no tool resolves:" "Este vagón choca con otros vagones del tren en archivos que ninguna herramienta resuelve:")"$'\n\n'"$files"$'\n\n'"$(say "The train left without it. Its orchestrator brings \`dev\` in once the train merges (\`bash .claude/scripts/aes-sync.sh <branch>\`); with its approval kept, it boards again by itself." "El tren salió sin él. Su orquestador trae \`dev\` cuando el tren se combine (\`bash .claude/scripts/aes-sync.sh <rama>\`); con su aprobación vigente, vuelve a subir solo.")" ;;
      *) echo "::warning::train: aes-train.sh build failed (exit $rc)."; bash .claude/scripts/aes-train.sh abandon >/dev/null 2>&1; return 0 ;;
    esac
  done
}
set_aside() {  # set_aside <N> <why-key> <body>: off the train, marked, told once
  gh pr edit "$1" --remove-label "$TRAIN_LABEL" >/dev/null 2>&1 || true
  [[ $2 == conflict ]] && gh issue edit "$1" --add-label aes:conflict >/dev/null 2>&1
  comment_once "$1" "train-$2-$(api "pulls/$1" --jq '.head.sha[0:12]')" "$3"
  echo "::notice::#$1 set aside from the train ($2)."
}
train_cleanup() {  # the cars of a train that landed: GitHub marks them merged; their labels and branches go
  local n ref
  gh pr list --base dev --state merged --label "$TRAIN_LABEL" --limit 30 --json number,headRefName --jq '.[] | "\(.number) \(.headRefName)"' \
  | while read -r n ref; do
    gh pr edit "$n" --remove-label "$TRAIN_LABEL" >/dev/null 2>&1 || true
    git fetch -q origin "$ref" 2>/dev/null && git merge-base --is-ancestor "origin/$ref" origin/dev 2>/dev/null \
      && as_app gh api -X DELETE "repos/$REPO/git/refs/heads/$ref" --silent 2>/dev/null && echo "train: #$n landed; branch $ref deleted."
  done
  for ref in $(git ls-remote --heads origin 'train/*' | awk '{sub("refs/heads/", "", $2); print $2}'); do
    git fetch -q origin "$ref" 2>/dev/null || continue
    if git merge-base --is-ancestor "origin/$ref" origin/dev && [[ -z "$(gh pr list --head "$ref" --state open --json number --jq '.[0].number // ""')" ]]; then
      as_app gh api -X DELETE "repos/$REPO/git/refs/heads/$ref" --silent 2>/dev/null && echo "train: $ref landed; branch deleted."
    fi
  done
}
train_red() {  # the train's CI failed
  local t=$1 head cars
  head=$(api "pulls/$t" --jq .head.sha)
  cars=$(git log --first-parent --format=%s "origin/dev..$head" 2>/dev/null | sed -nE 's/^aes-train: ([^ ]+) \(#([0-9]+)\)$/#\2 `\1`/p' | paste -sd' ')
  comment_once "$t" "train-red-${head:0:12}" "$(say "The train's CI failed. The failing tests carry their item's tag, which names the car: \`bash .claude/scripts/aes-train.sh drop <N>\` takes it off, and the flow builds a new train with the rest. Cars: $cars" "La CI del tren falló. Las pruebas que fallan llevan la etiqueta de su elemento, que nombra el vagón: \`bash .claude/scripts/aes-train.sh drop <N>\` lo baja, y el flujo arma un tren nuevo con el resto. Vagones: $cars")"
}

# ---------- sweep: every open PR again ----------
sweep() {
  local n ref base auto labels
  echo "Sweep of $REPO's open PRs."
  api "pulls?state=open&per_page=100" --paginate --jq '.[] | "\(.number) \(.head.ref) \(.base.ref) \(.auto_merge != null) \(.draft)"' \
  | while read -r n ref base auto draft; do
    [[ $draft == true ]] && continue
    [[ -z "$(verifier_of "$(api "pulls/$n" --jq .head.sha)")" ]] && head_status "$n"
    if [[ $ref == chore/* && $base == dev && $T0 == 1 ]]; then t0 "$n"; continue; fi
    if [[ $ref == spec/* && $base == dev && $PLAN == 1 ]]; then plan "$n"; [[ -n "$(flow_reviews "$n")" ]] && continue; fi
    if [[ $ref == train/* ]]; then [[ $auto == true ]] || train_approve "$n"; continue; fi
    # Still the flow's to approve? (a label aes:human put on later)
    if [[ $ENDS == 1 && $ref == task/* && $auto == true && -n "$(flow_reviews "$n")" ]] && ! human_approved "$n"; then task "$n" || true; fi
    [[ $auto == true ]] && continue
    land "$n" sweep
  done
  brake
  train_build
}

cmd=${1:-}; shift || true
case "$cmd" in
  head) head_status "${1:?usage: aes-flow.sh head <N>}" ;;
  approved) ev=${1:?usage: aes-flow.sh approved <review|status|sync|sweep> <N>…}; shift; for n in "$@"; do land "$n" "$ev"; done ;;
  task) land "${1:?usage: aes-flow.sh task <N>}" sweep ;;
  who) who "${1:?usage: aes-flow.sh who <N>}" ;;
  brake) brake ;;
  dev-green) if [[ $ENDS == 1 ]]; then sweep; fi ;;   # what waited for it goes on now, not at the next hour
  t0) t0 "${1:?usage: aes-flow.sh t0 <N>}" ;;
  plan) plan "${1:?usage: aes-flow.sh plan <N>}" ;;
  train-approve) train_approve "${1:?usage: aes-flow.sh train-approve <N>}" ;;
  update) update "${1:?usage: aes-flow.sh update <branch>}" ;;
  train-build) train_build ;;
  train-cleanup) train_cleanup ;;
  train-red) train_red "${1:?usage: aes-flow.sh train-red <train PR>}" ;;
  sweep) sweep ;;
  *) sed -n '2,/^set -uo/p' "$0" | sed '$d'; exit 2 ;;
esac
exit 0
