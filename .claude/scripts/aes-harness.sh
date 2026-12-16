#!/usr/bin/env bash
# AES — The automatic part of the aes-harness checklist (2.8.1, standard/05 §13).
#
# The aes-harness skill holds 18 lessons from earlier projects. Twelve of them can be checked by a program, and
# this script checks them, so nobody has to remember to: it runs on its own in aes-update.sh (each upgrade),
# before each release, and at an item's close when the CI went over the budget. The other items need judgement
# and stay in the skill. Item numbers are the skill's.
#
# Usage: bash .claude/scripts/aes-harness.sh [--gaps]      (from the project's root or a worktree of it)
#   --gaps   print only the gaps (what aes-update and the release use)
# Each line: <ok|gap|n/a|?> <item> <name>: <detail>. "?" means it could not be measured (no gh, no runs yet).
# Exit 0 always: a gap is a chore to write, not a broken build. AES_CI_BUDGET_MIN (5) is a task's CI budget.
set -uo pipefail
only_gaps=0; [[ "${1:-}" == "--gaps" ]] && only_gaps=1
cd "$(git rev-parse --show-toplevel)" || exit 2
root=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
budget=${AES_CI_BUDGET_MIN:-5}
gaps=0
say() {  # say <status> <item> <name> <detail>
  [[ "$1" == gap ]] && gaps=$((gaps + 1))
  (( only_gaps )) && [[ "$1" != gap ]] && return 0
  printf '%-4s %2s %s: %s\n' "$1" "$2" "$3" "$4"
}
tracked() { git ls-files -- "$@" 2>/dev/null | grep -vE '(^|/)node_modules/|^\.claude/|^\.opencode/' || true; }
action=.github/actions/aes-stack/action.yml
acc=tests/acceptance
pw=0; [[ -f $acc/package.json ]] && grep -q '"@playwright/test"' $acc/package.json && pw=1
pwconf=$(tracked "$acc/playwright.config.*" | head -n1)
mapfile -t acc_files < <(tracked "$acc/*" | grep -E '\.(ts|js|mjs|cjs|py|cs|java|rb)$')

# 1. A task's CI against the budget, from the last green run of aes.yml on a task branch.
item1() {
  local slug run secs top
  slug=$(git remote get-url origin 2>/dev/null | sed -nE 's#.*github\.com[:/]([^/]+/[^/.]+)(\.git)?$#\1#p')
  [[ -n "$slug" && -f "$root/.claude/scripts/agent-gh.sh" ]] || { say "?" 1 "CI under the budget" "no GitHub remote"; return; }
  run=$(cd "$root" && bash .claude/scripts/agent-gh.sh api "repos/$slug/actions/workflows/aes.yml/runs?status=success&event=pull_request&per_page=30" \
    --jq '[.workflow_runs[] | select(.head_branch | startswith("task/"))][0] | "\(.id) \((.updated_at|fromdate) - (.run_started_at|fromdate)) \(.head_branch)"' 2>/dev/null)
  [[ -n "$run" && "$run" != null* ]] || { say "?" 1 "CI under the budget" "no green task run to measure yet"; return; }
  read -r id secs br <<< "$run"
  top=$(cd "$root" && bash .claude/scripts/agent-gh.sh api "repos/$slug/actions/runs/$id/jobs" \
    --jq '[.jobs[].steps[] | {n: .name, s: ((.completed_at|fromdate) - (.started_at|fromdate))}] | sort_by(-.s) | .[0:2] | map("\(.n) \(.s) s") | join(", ")' 2>/dev/null)
  if (( secs > budget * 60 )); then say gap 1 "CI under the budget" "$((secs / 60)) min $((secs % 60)) s on $br (budget $budget min); slowest: $top"
  else say ok 1 "CI under the budget" "$((secs / 60)) min $((secs % 60)) s on $br; slowest: $top"; fi
}
item1

# 2. A build cache in CI.
if [[ ! -f $action ]]; then say "?" 2 "build cache" "no $action"
elif grep -qiE 'rust-cache|actions/cache|^[[:space:]]*cache:|cache-dependency-path' "$action"; then say ok 2 "build cache" "$action caches"
else say gap 2 "build cache" "$action installs the stack but caches nothing (a cache keyed by the lockfile)"; fi

# 3. The acceptance fixture starts what is already built.
if (( ${#acc_files[@]} == 0 )); then say n/a 3 "fixture reuses the build" "no acceptance tests"
else
  hit=$(grep -nE '(cargo|dotnet|go) run|npm run dev|npx vite\b' "${acc_files[@]}" 2>/dev/null \
    | grep -vE '^[^:]+:[0-9]+:[[:space:]]*(//|#|\*|/\*)' | head -n2 | cut -c1-120 | tr '\n' ' ')
  if [[ -n "$hit" ]]; then say gap 3 "fixture reuses the build" "it builds on every start: $hit"; else say ok 3 "fixture reuses the build" "no run-from-source in the fixtures"; fi
fi

# 4. Acceptance in parallel, a port per run and per worker.
if (( ${#acc_files[@]} == 0 )); then say n/a 4 "acceptance in parallel" "no acceptance tests"
else
  why=""
  [[ -n "$pwconf" ]] && grep -qE 'workers:[[:space:]]*1\b' "$pwconf" && why="workers: 1 in $pwconf"
  ports=$(grep -lE '(localhost|127\.0\.0\.1):[0-9]{2,5}\b|\b(port|PORT)[[:space:]]*[:=][[:space:]]*[0-9]{4}\b' "${acc_files[@]}" 2>/dev/null | xargs -r grep -L 'AES_PORT_' | head -n3 | tr '\n' ' ')
  [[ -n "$ports" ]] && why+="${why:+; }a fixed port, not from AES_PORT_<default>: $ports"
  if [[ -n "$why" ]]; then say gap 4 "acceptance in parallel" "$why"; else say ok 4 "acceptance in parallel" "no fixed port, no single worker"; fi
fi

# 5. Playwright's browsers cached in CI.
# 2.19.1 (Akashic_finance): a suite that only uses Playwright's API client (request) installs no browsers:
# nothing to cache. Before, only the "ms-playwright" text in the workflow counted, and that was a false gap.
if (( ! pw )); then say n/a 5 "browsers cached" "no Playwright"
elif ! grep -rqsE 'playwright[^#]*install' "$action" .github/workflows/; then say n/a 5 "browsers cached" "CI installs no browsers (API-only suite)"
elif grep -rqs 'ms-playwright' "$action" .github/workflows/aes.yml; then say ok 5 "browsers cached" "ms-playwright cached"
else say gap 5 "browsers cached" "CI downloads Playwright's browsers on every run (cache ~/.cache/ms-playwright by Playwright's version)"; fi

# 7. Rules about the code in the linter: the comment width, and .verify files that check the code's text.
# shellcheck disable=SC2016  # the $0 is awk's, searched for literally
verify_rules=$(tracked 'specs/*.verify' 'specs/**/*.verify' | xargs -r grep -lE 'columnas|columns|wc -L|length\(\$0\)|max-len' 2>/dev/null | head -n3 | tr '\n' ' ')
if grep -qs 'aes-comment-width' ci/stack.sh; then say ok 7 "code rules in the linter" "stack_validate checks the comment width"
elif [[ -n "$verify_rules" ]]; then say gap 7 "code rules in the linter" "a .verify checks the code's text, but validate.sh does not: $verify_rules(ci/aes-comment-width.sh in stack_validate)"
else say "?" 7 "code rules in the linter" "no width check; if the project has a width for comments, ci/aes-comment-width.sh in stack_validate"; fi

# 8. A formatter checked in validate.sh, per language (the same format on every machine and in CI).
langs=$(bash ci/stack.sh declared 2>/dev/null | sed -n 's/^languages: //p')
missing=""
for l in $langs; do
  case "$l" in
    rust) re='cargo fmt' ;;
    typescript|javascript) re='prettier|biome|dprint|run format' ;;
    csharp) re='dotnet format|csharpier' ;;
    python) re='ruff format|black' ;;
    go) re='gofmt|goimports' ;;
    java|kotlin) re='spotless|ktlint|ktfmt|google-java-format' ;;
    *) continue ;;
  esac
  # The adapter may run it through a package script (`npm run lint` with `prettier --check` inside): look in
  # the package.json scripts too (2.12.2: aes-todo's REL-001 reported a gap that was not there).
  grep -qsE "$re" ci/stack.sh && continue
  pkg_scripts=$(tracked 'package.json' '*/package.json' '*/*/package.json' | xargs -r node -e '
    for (const f of process.argv.slice(1)) { try { const s = require(require("path").resolve(f)).scripts || {};
      for (const v of Object.values(s)) console.log(v); } catch {} }' 2>/dev/null)
  if [[ $l =~ ^(typescript|javascript)$ ]] && grep -qE 'prettier|biome|dprint' <<< "$pkg_scripts" && grep -qE 'run (lint|format)|npm (run )?test|lint' ci/stack.sh; then continue; fi
  missing+="$l "
done
missing=$(tr ' ' '\n' <<< "$missing" | sed 's/^javascript$/typescript/' | sort -u | xargs)
if [[ -z "$langs" ]]; then say "?" 8 "formatter in validate" "ci/stack.sh declares no languages"
elif [[ -n "${missing// /}" ]]; then say gap 8 "formatter in validate" "stack_validate checks no formatter for: $missing"
else say ok 8 "formatter in validate" "a format check for: $langs"; fi

# 10. Tests that wait for real time (the guard rejects new ones; these are the old ones).
timing=$(tracked | grep -E '(^|/)(tests?|specs?|__tests__)/|[._-](test|spec)s?\.' | grep -vE '\.verify$|(^|/)(fixtures|support|common|helpers)/' \
  | xargs -r grep -lE "waitForTimeout\(|thread::sleep\(|tokio::time::sleep\(|time\.sleep\(|Thread\.sleep\(|Task\.Delay\(|[\"']\+?-?[0-9]*\.[0-9]+ *seconds?[\"']" 2>/dev/null | head -n5 | tr '\n' ' ')
if [[ -n "$timing" ]]; then say gap 10 "time is an input" "tests that wait for real time: $timing"; else say ok 10 "time is an input" "no test waits for real time"; fi

# 13. A short wait in RED.
if (( ! pw )) || [[ -z "$pwconf" ]]; then say n/a 13 "short wait in RED" "no Playwright config"
elif grep -q 'AES_EXPECT_TIMEOUT' "$pwconf"; then say ok 13 "short wait in RED" "$pwconf reads AES_EXPECT_TIMEOUT"
else say gap 13 "short wait in RED" "$pwconf does not read AES_EXPECT_TIMEOUT (a RED test waits the full timeout)"; fi

# 14. Files that most task PRs touch: where parallel items collide.
hot=$(git log origin/dev --first-parent --merges -n 40 --format='%H %s' 2>/dev/null | grep -E 'from [^ ]+/task/' | head -n 15 | while read -r h _; do
  git diff --name-only "$h^1" "$h" 2>/dev/null; done \
  | grep -vE '^(docs|specs|tests/acceptance)/|(^|/)(package-lock\.json|Cargo\.lock|yarn\.lock|pnpm-lock\.yaml)$|\.(md|snap)$' \
  | sort | uniq -c | sort -rn | awk '$1 >= 5 { printf "%s (%d PRs) ", $2, $1 }' | cut -c1-200)
n_task=$(git log origin/dev --first-parent --merges -n 40 --format='%s' 2>/dev/null | grep -cE 'from [^ ]+/task/')
if (( n_task < 5 )); then say "?" 14 "shared files split" "fewer than 5 task merges to measure"
elif [[ -n "$hot" ]]; then say gap 14 "shared files split" "touched by 5 or more of the last $((n_task < 15 ? n_task : 15)) task PRs: $hot"
else say ok 14 "shared files split" "no file in 5 or more of the last task PRs"; fi

# 15. Migrations with a timestamp version: the last one added.
# Only migration files: not a README, .gitkeep or another note in the folder (2.19.1, Akashic_finance: an empty
# migrations/ with a README was "the last migration, numbered by hand").
last_mig=$(git log --diff-filter=A --name-only --format= -- '*/migrations/*' 'migrations/*' 2>/dev/null | grep -v '^$' \
  | grep -vE '(^|/)(README[^/]*|\.gitkeep|\.keep|[^/]*\.(md|txt))$' | grep -vE '^(\.[^/]+|node_modules|vendor)/' \
  | while IFS= read -r m; do [[ -e "$m" ]] && { echo "$m"; break; }; done)   # still there, and not a tool's (.claude/…)
if [[ -z "$last_mig" ]]; then say n/a 15 "timestamp migrations" "no migrations"
elif [[ "$(basename "$last_mig")" =~ ^[0-9]{14}_ ]]; then say ok 15 "timestamp migrations" "last: $(basename "$last_mig")"
else say gap 15 "timestamp migrations" "the last one added is numbered by hand: $last_mig"; fi

# 18. The profile's feedback section.
if grep -qiE '^#+ *Feedback speed' docs/project-profile.md 2>/dev/null; then say ok 18 "feedback rules in the profile" "docs/project-profile.md"
else say gap 18 "feedback rules in the profile" "docs/project-profile.md has no \"Feedback speed\" section (05 §13)"; fi

(( only_gaps )) || echo "— $gaps gap(s). Items 6, 9, 11, 12, 16 and 17 need judgement: the aes-harness skill."
exit 0
