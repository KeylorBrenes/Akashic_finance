#!/usr/bin/env bash
# AES — CI guard (layer L3, see standard/05 §10 and 06 §9)
#
# It must run with the copy of this script taken from the protected branch,
# never with the one from the agent's branch. See .github/workflows/aes.yml.
#
# Variables:
#   BASE_REF            trusted ref (origin/dev by default; in a hotfix, origin/main)
#   TASK_SCOPE_FILE     path, inside BASE_REF, of the task's .scope
#                       (e.g. specs/US-005/TASK-014.scope). One glob per line. An integration group
#                       (2.3, 04 §5) gives several, separated by spaces: the surface is their union and
#                       the budgets add up; the tasks must be linked by "Depends on:".
#   AES_ALLOW_MARKERS   "1" only if someone other than the programmer
#                       approved the markers (e.g. a PR label put on by a CODEOWNER)
#   AES_ALLOW_DEPS      "1" only if dependency changes were approved
#   AES_ALLOW_BUDGET    "1" only if the human approved going over the task's production budget
#                       With AES_APPROVALS="ends" in BASE_REF's .claude/aes.env (2.26.0) neither of the two is asked for:
#                       aes-vet.mjs looks the packages up, and a budget passed needs the programmer's review of it
#   AES_BUDGET_TOLERANCE  percentage over the budget that still passes (25 by default)
#   AES_INLINE_TESTS_RE   start of the unit tests that live in the same file as the code (2.3): the
#                       added lines from that line on count as tests. Rust's #[cfg(test)] by default
#   AES_REVIEW_LIMIT    added lines of the whole PR (production + tests) above which it warns (800)
#   AES_BUDGET_KEEP     % of the budget that new commits may add and keep aes:budget-approved (10)
#   AES_HELPER_RE       declarations that count as test helpers (2.6.2; JS/TS, Rust and Python by default)
#   AES_TIMING_RE       what counts as a test waiting for real time (2.7.3)
#
# Helper modes for the workflow:
#   aes-guard.sh --deps-changed <from> <to>   dependency files changed between two commits
#   aes-guard.sh --count <from> <to>          "<production> <tests>" lines added between two commits
#   aes-guard.sh --budget <ref> <TASK-NNN.md>   its production budget as written in <ref>, or nothing (2.26.0)
#   aes-guard.sh --review [head]              the task's last Budget-Review: "<before>\t<after>\t<text>" (2.26.0)
#   aes-guard.sh --helpers                   only the repeated test helpers (qa/ branches)
#   aes-guard.sh --keep-budget <from> <to>    prints "keep" if the production added between the two
#                                             commits is within AES_BUDGET_KEEP % of the budget
#
# Exit codes: 0 = OK, 1 = violation.
set -euo pipefail

# Only the local invocation may defer review decisions. Never impersonate an approval.
pending=0
if [[ ${1:-} == --preflight ]]; then pending=1; shift; fi
LATER="The human decides it with that label on the PR; the role is not BLOCKED by it: copy this line into the report."
BASE="${BASE_REF:-origin/dev}"
SCOPE_PATH="${TASK_SCOPE_FILE:-}"
ALLOW_MARKERS="${AES_ALLOW_MARKERS:-0}"
ALLOW_DEPS="${AES_ALLOW_DEPS:-0}"
ALLOW_BUDGET="${AES_ALLOW_BUDGET:-0}"
TOLERANCE="${AES_BUDGET_TOLERANCE:-25}"
INLINE_RE="${AES_INLINE_TESTS_RE:-^[[:space:]]*#\[cfg\(test\)\]}"
REVIEW_LIMIT="${AES_REVIEW_LIMIT:-800}"
KEEP="${AES_BUDGET_KEEP:-10}"
read -r -a SCOPES <<< "$SCOPE_PATH"
# From the base, never from the branch: who approves what is a protected file the human approved.
ENDS=0; [[ "$(git show "$BASE:.claude/aes.env" 2>/dev/null | sed -nE 's/^AES_APPROVALS="?([a-z]+)"?.*/\1/p' | tail -n1)" == ends ]] && ENDS=1

# Paths the programmer can never touch. Adjust in the project profile.
PROTECTED_RE='^(tests/acceptance/|specs/|ci/|\.github/|\.claude/|\.opencode/|\.codex/|\.agents/|\.opencodereview/|docs/ci/|opencode\.json$|AGENTS\.md$|CLAUDE\.md$)'
# Manifests, lockfiles, package sources and local tools. Changing the source or a
# tool is as sensitive as changing a package (FL of nuget.config and dotnet-tools.json).
DEPS_RE='(^|/)(package\.json|package-lock\.json|pnpm-lock\.yaml|yarn\.lock|requirements[^/]*\.txt|poetry\.lock|pyproject\.toml|uv\.lock|Cargo\.toml|Cargo\.lock|go\.mod|go\.sum|[^/]*\.csproj|packages\.lock\.json|Directory\.Packages\.props|composer\.(json|lock)|Gemfile(\.lock)?|nuget\.config|NuGet\.Config|\.npmrc|\.yarnrc(\.yml)?|pip\.conf|global\.json|\.config/dotnet-tools\.json)$'
# Since 2.5 the dependency files come from ci/ecosystems.tsv (every package ecosystem AES knows),
# next to this script; the list above is the fallback.
if [[ -f "$(dirname "$0")/ecosystems.tsv" ]]; then
  DEPS_RE=$(awk -F'\t' '!/^#/ && $2 == "pkg" { printf "%s%s", (n++ ? "|" : ""), $3 }' "$(dirname "$0")/ecosystems.tsv")
fi
# Test files: they do not count toward the production budget.
TESTS_RE='(^|/)(tests?|specs?|__tests__)/|[._-](test|spec)s?\.'
# Markers of skipping, silencing or swallowed errors.
MARKERS_RE='\.skip\(|\bxit\(|\bxdescribe\(|@Disabled|@Ignore|#\[ignore\]|pytest\.mark\.skip|Skip *= *"|eslint-disable|@ts-ignore|@ts-expect-error|#[[:space:]]*type:[[:space:]]*ignore|#pragma warning disable|noqa|nosemgrep|NOSONAR|\bTODO\b|\bFIXME\b|\bHACK\b|catch *(\([^)]*\))? *\{ *\}|except[^:]*: *pass'
# Comments that justify a shortcut (2.6): an agent writes why the workaround is fine, the next agent copies
# the workaround as the project's pattern. They are markers like any other: the root cause is fixed, or the
# human approves them (aes:markers-approved). AES_JUSTIFY_RE extends the list with the project's words.
# "temporary" and "temporal" count only as qualifiers of a fix (2.6.3): a temporary base, folder or password
# is not a shortcut (aes-todo CH-009).
JUSTIFY_RE='(//|/\*|^\+[[:space:]]*\*|^\+[[:space:]]*#|--|<!--).*\b([Ww]orkaround|[Hh]acky?|[Kk]ludge|[Qq]uick[ -]fix|[Bb]and-?aid|[Ff]or now|[Tt]emporary[[:space:]]+(fix|workaround|hack|solution|patch|measure)|[Tt]emporarily[[:space:]]+(disabl(e|ed|ing)|skip(ped|ping)?|bypass(ed|ing)?|ignor(e|ed|ing))|[Uu]ntil we|[Nn]ot ideal|[Pp]or ahora|(soluci(o|ó)n|arreglo|parche|medida|c(o|ó)digo)[[:space:]]+(temporal|provisional)|[Tt]emporalmente|[Pp]rovisionalmente|de forma (temporal|provisional)|[Pp]arche|[Mm]ientras tanto|[Ss]oluci(o|ó)n r(a|á)pida)\b'
[[ -n "${AES_JUSTIFY_RE:-}" ]] && JUSTIFY_RE="$JUSTIFY_RE|$AES_JUSTIFY_RE"

# Repeated test helpers (2.6.2): each new test file copied the previous one's helpers (login, the
#    accessibility report, the test server), so every qa/ PR grew by hundreds of lines nobody needs to
#    read (aes-todo US-003: 7 helpers in 2 to 4 files). A helper declared at the top level of a test file
#    must not exist at the top level of another test file of the same suite (its first two folders): it goes to a shared module (for Playwright,
#    tests/acceptance/support/) and is imported. JS/TS, Rust and Python; AES_HELPER_RE replaces the pattern.
report() { printf '%s\n' "$*"; }
# The added lines of a file, as a -U0 diff (2.12.0). In CI: the branch against its base. Run by hand with
# uncommitted work (QA delivers without committing, aes-todo US-009 P3), AES_WT_MB holds the merge base and
# the diff is against the working tree; an untracked file is all new.
gdiff() {  # gdiff <file>
  if [[ -n "${AES_WT_MB:-}" ]]; then
    if git ls-files --error-unmatch -- "$1" >/dev/null 2>&1; then git diff "$AES_WT_MB" -U0 -- "$1"
    else printf '@@ -0,0 +1,%d @@\n' "$(wc -l < "$1")"; sed 's/^/+/' "$1"; fi
  else git diff "$BASE"...HEAD -U0 -- "$1"; fi
}
check_helpers() {  # check_helpers <changed files>: 1 if a new helper repeats one of another test file
  local HELPER_RE all_tests repeated rc file suite decl name others o
  HELPER_RE="${AES_HELPER_RE:-^(export[[:space:]]+)?(async[[:space:]]+)?function[[:space:]]+[A-Za-z_][A-Za-z0-9_]*|^(export[[:space:]]+)?const[[:space:]]+[A-Za-z_][A-Za-z0-9_]*[[:space:]]*=[[:space:]]*(async[[:space:]]*)?(\(|function)|^(pub[[:space:]]+)?(async[[:space:]]+)?fn[[:space:]]+[a-z_][a-z0-9_]*|^(pub[[:space:]]+)?struct[[:space:]]+[A-Z][A-Za-z0-9_]*|^(async[[:space:]]+)?def[[:space:]]+[a-z_][a-z0-9_]*}"
  helper_name() { sed -E 's/^(export|pub|async|function|const|fn|struct|def|[[:space:]])+//; s/[^A-Za-z0-9_].*//'; }
  all_tests=$( { git ls-tree -r --name-only HEAD; [[ -n "${AES_WT_MB:-}" ]] && git ls-files --others --exclude-standard; } | grep -E "$TESTS_RE" | sort -u || true)
  repeated=""; rc=0
  while IFS= read -r file; do
    [[ -z "$file" || ! -f "$file" ]] && continue
    grep -qE "$TESTS_RE" <<< "$file" || continue
    [[ "$file" =~ ^specs/ || "$file" == *.md ]] && continue   # plans and notes are not tests (2.12.1, US-007 P7)
    suite=$(cut -d/ -f1-2 <<< "$file")  # the same suite (tests/acceptance, src/server…): it can share a module
    while IFS= read -r decl; do
      name=$(helper_name <<< "$decl")
      if [[ -z "$name" || "$name" == main ]]; then continue; fi
      others=""
      while IFS= read -r o; do
        if [[ -f "$o" ]] && grep -qE "^(export[[:space:]]+|pub[[:space:]]+)?(async[[:space:]]+)?(function|const|fn|struct|def)[[:space:]]+$name([^A-Za-z0-9_]|$)" "$o"; then
          others+="${others:+ }$o"
        fi
      done < <(grep -vxF "$file" <<< "$all_tests" | grep -F "$suite/" || true)
      if [[ -n "$others" ]]; then repeated+="$file: $name (also in $others)"$'\n'; fi
    done < <(gdiff "$file" | sed -n 's/^+\([^+]\)/\1/p' | grep -E "$HELPER_RE" || true)
  done <<< "$1"
  # The same helper under another name (2.6.3): renaming a copy satisfied the check above (aes-todo
  # CH-009, QA). A new top-level block whose text, with its own name blanked and the spacing ignored, is
  # another test file's block of the same suite is a copy too. Blocks under 3 lines are left alone.
  if command -v node >/dev/null; then
    repeated+=$(CHANGED="$1" ALL="$all_tests" BASE="$BASE" AES_WT_MB="${AES_WT_MB:-}" node - <<'JS' || true
const { execFileSync } = require('node:child_process');
const { readFileSync, existsSync } = require('node:fs');
const decl = /^(?:export\s+|pub\s+)?(?:async\s+)?(?:function|const|fn|struct|def)\s+([A-Za-z_][A-Za-z0-9_]*)/;
const blocks = (file) => {
  if (!existsSync(file)) return [];
  const lines = readFileSync(file, 'utf8').replace(/\r/g, '').split('\n');
  const out = [];
  for (let i = 0; i < lines.length; i++) {
    const m = decl.exec(lines[i]); if (!m) continue;
    let j = i + 1;
    while (j < lines.length && !(/^\S/.test(lines[j]) && !/^[}\])]/.test(lines[j]))) j++;
    const body = lines.slice(i, j).filter((l) => l.trim() && !/^\s*(\/\/|#)/.test(l));
    if (body.length < 3) continue;
    const norm = body.join('\n').replace(/^(export|pub)\s+/, '').replace(new RegExp(`\\b${m[1]}\\b`, 'g'), '_').replace(/\s+/g, ' ').trim();
    out.push({ name: m[1], line: i + 1, norm });
  }
  return out;
};
const all = (process.env.ALL || '').split('\n').filter(Boolean);
const found = [];
for (const file of (process.env.CHANGED || '').split('\n').filter(Boolean)) {
  if (!all.includes(file)) continue;
  const suite = file.split('/').slice(0, 2).join('/') + '/';
  let diff = '';
  try {
    const mb = process.env.AES_WT_MB;
    let tracked = true;
    if (mb) { try { execFileSync('git', ['ls-files', '--error-unmatch', '--', file], { stdio: 'ignore' }); } catch { tracked = false; } }
    if (mb && !tracked) diff = `@@ -0,0 +1,${readFileSync(file, 'utf8').split('\n').length} @@\n`;
    else diff = execFileSync('git', ['diff', mb || `${process.env.BASE}...HEAD`, '-U0', '--', file], { encoding: 'utf8' });
  } catch { continue; }
  const added = new Set();
  for (const h of diff.matchAll(/^@@ -\S+ \+(\d+)(?:,(\d+))? @@/gm)) {
    const start = Number(h[1]), n = h[2] === undefined ? 1 : Number(h[2]);
    for (let k = 0; k < n; k++) added.add(start + k);
  }
  const others = all.filter((o) => o !== file && o.startsWith(suite)).flatMap((o) => blocks(o).map((b) => ({ ...b, file: o })));
  for (const b of blocks(file).filter((x) => added.has(x.line))) {
    const twin = others.find((o) => o.norm === b.norm && o.name !== b.name);
    if (twin) found.push(`${file}: ${b.name} is a copy of ${twin.name} (${twin.file})`);
  }
}
if (found.length) process.stdout.write(found.join('\n') + '\n');
JS
)
  fi
  if [[ -n "$repeated" ]]; then
    if (( pending )); then
      report "PENDING [aes:markers-approved] $LATER"
        elif [[ "$ALLOW_MARKERS" == "1" ]]; then
      report "WARN [helpers] Test helpers repeated in other test files, approved by the human:"
    else
      report "FAIL [helpers] Test helpers repeated in other test files: move them to a shared module (Playwright: tests/acceptance/support/) and import them, in a struct: commit (AES 05 §3.2):"
      rc=1
    fi
    report "${repeated%$'\n'}"
  fi
  return $rc
}

# A test that waits for real time (2.7.3). Its result depends on how fast the machine is: aes-todo's
# BUG-008 set a lock to "now + 0.2 s" and read it in a second query, and a slow CI runner read it after it
# had expired, turning unrelated PRs red. Logic that depends on time takes the clock (or "now") as a
# parameter, and its tests pass a fixed one; a browser test uses Playwright's clock. An added line of a
# test file that sleeps or sets a sub-second offset from "now" fails; aes:markers-approved accepts one the
# human has looked at (a timeout test with a wide margin). AES_TIMING_RE replaces the pattern.
TIMING_RE="${AES_TIMING_RE:-(\bthread::sleep\(|\btokio::time::sleep\(|\btime\.sleep\(|\bThread\.sleep\(|\bTask\.Delay\(|\bwaitForTimeout\(|\bsetTimeout\([^,]*,[[:space:]]*[0-9]+|\bsleep\([[:space:]]*[0-9]|[\"']\+?-?[0-9]*\.[0-9]+[[:space:]]*seconds?[\"']|\b(sleep|usleep)[[:space:]]+[0-9])}"
check_timing() {  # check_timing <changed files>
  local file hits="" line from n
  while IFS= read -r file; do
    [[ -n "$file" && -f "$file" ]] || continue
    # Helpers that poll for a server to come up, and verification scripts, wait on purpose.
    [[ "$file" == *.verify || "$file" =~ (^|/)(fixtures|support|common|helpers)/ ]] && continue
    # Plans and notes are not tests: a design note that quotes setTimeout(…, 8000) is a FAIL otherwise
    # (2.12.1, aes-todo US-007 P7).
    [[ "$file" =~ ^specs/ || "$file" == *.md ]] && continue
    # A test file, or the inline test module of a source file (AES_INLINE_TESTS_RE; BUG-008 was in one).
    from=0
    if ! grep -qE "$TESTS_RE" <<< "$file"; then
      [[ "$file" == *.rs ]] || continue
      from=$(grep -nE "$INLINE_RE" "$file" | head -n1 | cut -d: -f1); [[ -n "$from" ]] || continue
    fi
    while IFS=$'\t' read -r n line; do
      (( n > from )) && grep -qE "$TIMING_RE" <<< "$line" && hits+="$file:$n: ${line:0:120}"$'\n'
    done < <(gdiff "$file" | awk '/^@@/ { split($3, a, ","); n = substr(a[1], 2) + 0; next } /^\+\+\+/ { next } /^\+/ { print n "\t" substr($0, 2); n++ }')
  done <<< "$1"
  [[ -z "$hits" ]] && return 0
  if (( pending )); then
    report "PENDING [aes:markers-approved] $LATER"
    report "${hits%$'\n'}"; return 0
  elif [[ "$ALLOW_MARKERS" == "1" ]]; then
    report "WARN [timing] Tests that wait for real time, approved by the human:"; report "${hits%$'\n'}"; return 0
  fi
  report "FAIL [timing] A test that waits for real time or depends on a sub-second margin from \"now\": its result depends on how fast the machine is. Pass the clock (or \"now\") to the code as a parameter and a fixed one in the test; in a browser, Playwright's clock (page.clock). AES 05 §2.7:"
  report "${hits%$'\n'}"
  return 1
}

# A fixed port in the acceptance tests (2.7.1): runs with servers get their own ports (aes-lock.sh exports
# AES_PORT_<default>), and a test that writes 5080 by hand collides with another run, or makes the lock
# keep a single slot. An added line in tests/acceptance/ that names a default port of AES_PORTS must read
# AES_PORT_<port> (with the default as its fallback).
check_ports() {  # check_ports <changed files>
  local ports p file hits="" line
  ports=$(git show "HEAD:.claude/aes.env" 2>/dev/null | sed -nE 's/^AES_PORTS="?([0-9 ]*)"?.*/\1/p' | head -n1)
  [[ -n "$ports" ]] || return 0
  while IFS= read -r file; do
    [[ "$file" == tests/acceptance/* && "$file" != *.md && -f "$file" ]] || continue
    while IFS= read -r line; do
      [[ "$line" == *AES_PORT_* ]] && continue
      for p in $ports; do
        if grep -qE "(^|[^0-9])$p([^0-9]|$)" <<< "$line"; then hits+="$file: ${line:0:120}"$'\n'; break; fi
      done
    done < <(gdiff "$file" | sed -n 's/^+\([^+]\)/\1/p')
  done <<< "$1"
  [[ -z "$hits" ]] && return 0
  report "FAIL [ports] A fixed port in the acceptance tests: read process.env.AES_PORT_<port> with the port as the fallback (aes-lock.sh gives each run its own, 04 §5):"
  report "${hits%$'\n'}"
  return 1
}

# CI helper mode (2.6.2): only the checks of the tests (repeated helpers, fixed ports), for the branches
# the full guard does not run on (qa/<ID>).
if [[ "${1:-}" == --helpers ]]; then
  # Run by hand with uncommitted changes (QA's delivery): look at the working tree too (2.12.0).
  if [[ "${GITHUB_ACTIONS:-}" != true && -n "$(git status --porcelain --untracked-files=normal 2>/dev/null)" ]]; then
    AES_WT_MB=$(git merge-base "$BASE" HEAD); export AES_WT_MB
    ch=$( { git diff --name-only "$AES_WT_MB"; git ls-files --others --exclude-standard; } | sort -u)
    report "AES guard (tests): including uncommitted work."
  else
    ch=$(git diff --name-only "$BASE"...HEAD)
  fi
  rc=0
  check_helpers "$ch" || rc=1
  check_ports "$ch" || rc=1
  check_timing "$ch" || rc=1
  (( rc )) || report "AES guard (tests): OK"
  exit $rc
fi

# CI helper mode (1.4.1): did any dependency file change between two commits? It prints the ones
# that changed (empty = none). The workflow uses it to keep aes:deps-approved on a new commit
# that does not touch dependencies: the approval still holds for what the human reviewed.
if [[ "${1:-}" == --deps-changed ]]; then
  git diff --name-only "${2:?--deps-changed <from> <to>}" "${3:?--deps-changed <from> <to>}" | grep -E "$DEPS_RE" || true
  exit 0
fi

# Lines added in <range>, split into production and tests: "<prod> <tests>". Tests are the test
# files plus, in a code file, the added lines from the first inline-tests marker on (AES_INLINE_TESTS_RE,
# read in the range's last commit). Production does not count blank lines or comment-only lines.
# Dependency files, documentation and generated code count for neither. Lines that only change their
# indentation, and a renamed file's unchanged lines, do not count either (2.12.1: -w -M; aes-todo US-007 P5,
# 258 lines against 170 because a block lost a level and git saw a rename as a new file).
count_lines() {  # count_lines <from> <to> [generated list]
  local from=$1 to=$2 gen=${3:-} prod=0 tests=0 added file old start p t
  while IFS=$'\t' read -r added _ file old; do
    [[ -z "$file" || "$added" == "-" ]] && continue
    grep -qE "$DEPS_RE|\.md$" <<< "$file" && continue
    [[ -n "$gen" ]] && grep -qxF "$file" <<< "$gen" && continue
    if grep -qE "$TESTS_RE" <<< "$file"; then tests=$((tests + added)); continue; fi
    start=$(git show "$to:$file" 2>/dev/null | grep -nE "$INLINE_RE" | head -n1 | cut -d: -f1 || true)
    read -r p t < <(git diff -U0 -w -M40% "$from" "$to" -- "$old" "$file" | awk -v s="${start:-0}" '
      /^@@/ { split($3, a, ","); n = substr(a[1], 2) + 0; next }
      /^\+\+\+/ { next }
      /^\+/ {
        if (s > 0 && n >= s) t++
        else { l = substr($0, 2)
               if (l !~ /^[ \t]*$/ && l !~ /^[ \t]*(\/\/|\/\*|\*|--|<!--|#($|[^[!]))/) p++ }
        n++ }
      END { print p + 0, t + 0 }')
    prod=$((prod + p)); tests=$((tests + t))
  done < <(git diff --numstat -w -M40% "$from" "$to" | perl -ne '
             chomp; my ($a, $d, $p) = split /\t/, $_, 3; my ($o, $n) = ($p, $p);
             if ($p =~ /\{(.*?) => (.*?)\}/) { ($o = $p) =~ s/\{(.*?) => (.*?)\}/$1/; ($n = $p) =~ s/\{(.*?) => (.*?)\}/$2/; }
             elsif ($p =~ /^(.*) => (.*)$/) { ($o, $n) = ($1, $2); }
             s#//+#/#g for $o, $n; print "$a\t$d\t$n\t$o\n";')
  echo "$prod $tests"
}

# The sum of one field over the tasks' specifications in the base ("**Production budget:** N").
# 2.18.2 (Akashic_finance FL-SP-001-3): under a "## Budget" / "## Presupuesto" heading the short names count too
# ("**Producción:** 260", "**Tests:** 120"); before, such a note had its budget skipped in silence.
budget_sum() {  # budget_sum <regex of the field name> <regex of its short name under a budget heading>
  local total="" sc n
  for sc in "${SCOPES[@]}"; do
    n=$( { git show "$BASE:${sc%.scope}.md" 2>/dev/null || true; } | awk -v long="$1" -v short="$2" '
      /^#+[[:space:]]/ { inb = ($0 ~ /[Bb]udget|[Pp]resupuesto/) }
      { re = "^[-*[:space:]]*[*][*](" long (inb && short != "" ? "|" short : "") ")[*]?[*]?:[*]?[*]?[[:space:]]*~?[0-9]" }
      $0 ~ re { sub(/^[^:]*:[*]*[[:space:]]*~?/, ""); match($0, /^[0-9]+/); if (RLENGTH > 0) { print substr($0, 1, RLENGTH); exit } }')
    [[ -n "$n" ]] && total=$(( ${total:-0} + n ))
  done
  echo "$total"
}
PROD_FIELD='Production budget|Presupuesto de producci(o|ó)n'
PROD_SHORT='Production|Producci(o|ó)n'
TEST_FIELD='Test budget|Presupuesto de pruebas'
TEST_SHORT='Tests|Pruebas'

# The last review of the budget in this branch (2.26.0): a commit whose message has "Budget-Review: TASK-NNN: <text>". The
# lines before and after are counted here, never read from the message. The task's name matters: a branch on top of
# another one carries its commits. Prints "<before>\t<after>\t<text>".
ids_here=$(for sc in "${SCOPES[@]}"; do basename "${sc%.scope}"; done | paste -sd' ')
own_count() { count_lines "$(git merge-base "$BASE" "$1")" "$1" | cut -d' ' -f1; }   # its own production at one commit
budget_review() {  # budget_review [head]
  local c text id
  while read -r c; do
    text=$(git show -s --format=%B "$c" | awk '/^Budget-Review:/ { on = 1 } on && /^[[:space:]]*$/ { exit } on { printf "%s ", $0 }' | tr '\t' ' ')
    text=${text#Budget-Review:}
    for id in $ids_here; do
      if [[ "$text" =~ (^|[^A-Za-z0-9-])$id([^0-9-]|$) ]] && (( ${#text} - ${#id} >= 25 )); then
        printf '%s\t%s\t%s\n' "$(own_count "$c^")" "$(own_count "$c")" "$(sed 's/^ *//; s/ *$//' <<< "$text")"; return
      fi
    done
  done < <(git log --format=%H --grep='^Budget-Review:' "$BASE..${1:-HEAD}")
}

if [[ "${1:-}" == --review ]]; then budget_review "${2:-HEAD}"; exit 0; fi   # the same, for the verifier's report and the demo
if [[ "${1:-}" == --count ]]; then   # --count <from> <to>: "<production> <tests>" lines added
  count_lines "${2:?--count <from> <to>}" "${3:?--count <from> <to>}"
  exit 0
fi

if [[ "${1:-}" == --budget ]]; then   # one reader for the guard, the flow and the demo
  BASE=${2:?--budget <ref> <TASK-NNN.md>}; SCOPES=("${3%.md}.scope"); budget_sum "$PROD_FIELD" "$PROD_SHORT"; exit 0
fi
if [[ "${1:-}" == --keep-budget ]]; then
  from=${2:?--keep-budget <from> <to>}; to=${3:?--keep-budget <from> <to>}
  budget=$(budget_sum "$PROD_FIELD" "$PROD_SHORT")
  [[ -n "$budget" ]] || exit 0
  # What the PR itself added between the two commits: its own production at <to> minus at <from>, each from
  # its merge base, so the target branch brought in between does not count (2.18.1).
  read -r own_to _ < <(count_lines "$(git merge-base "$BASE" "$to" 2>/dev/null || echo "$from")" "$to")
  read -r own_from _ < <(count_lines "$(git merge-base "$BASE" "$from" 2>/dev/null || echo "$from")" "$from")
  added=$(( own_to - own_from )); (( added < 0 )) && added=0
  (( added * 100 <= budget * KEEP )) && echo keep
  exit 0
fi

fail=0

# A move touches both paths. Keep literal Unicode names and reject controls
# before sending paths to the line-oriented scope and budget checks below.
changed=$(git diff --no-renames --name-only -z "$BASE"...HEAD | perl -0ne '
  chomp;
  if (/[[:cntrl:]]/) { die "Control character in a changed path\n" }
  print "$_\n";
') || { report "FAIL [surface] Cannot list the changed paths safely."; exit 1; }
if [[ -z "$changed" ]]; then
  report "AES guard: no changes relative to $BASE."
  exit 0
fi

# 1. Protected paths
protected_hits=$(grep -E "$PROTECTED_RE" <<< "$changed" || true)
if [[ -n "$protected_hits" ]]; then
  report "FAIL [protected] The diff modifies protected paths:"
  report "$protected_hits"
  fail=1
fi

# 2. Change surface (read from the protected branch, not from the agent's)
if [[ -n "$SCOPE_PATH" ]]; then
  scope=""; missing_scope=0
  for sc in "${SCOPES[@]}"; do
    if part=$(git show "$BASE:$sc" 2>/dev/null); then scope+="$part"$'\n'
    else report "FAIL [surface] $sc does not exist in $BASE. Publish the surface before delegating."; missing_scope=1; fi
  done
  # An integration group (04 §5): each task is linked to another of the group by "Depends on:".
  if (( ${#SCOPES[@]} > 1 )); then
    ids=$(for sc in "${SCOPES[@]}"; do basename "${sc%.scope}"; done)
    for sc in "${SCOPES[@]}"; do
      me=$(basename "${sc%.scope}")
      linked=0
      for other in $ids; do
        [[ "$other" == "$me" ]] && continue
        for pair in "$me:$other" "$other:$me"; do
          a=${pair%%:*}; b=${pair##*:}
          if git show "$BASE:$(dirname "$sc")/$a.md" 2>/dev/null \
             | grep -iE '^[-*[:space:]]*\*\*(Depends on|Depende de):\*\*' | grep "$b" >/dev/null; then linked=1; fi
        done
      done
      if (( linked == 0 )); then
        report "FAIL [group] $me is in an integration group but no other task of the group depends on it, nor it on them (04 §5)."
        fail=1
      fi
    done
    report "INFO [group] Integration group: $(paste -sd' ' <<< "$ids"); surface = the union, budget = the sum."
  fi
  if (( missing_scope )); then
    fail=1
  else
    while IFS= read -r file; do
      [[ -z "$file" ]] && continue
      ok=0
      while IFS= read -r glob; do
        glob="${glob%%#*}"; glob="${glob//[[:space:]]/}"
        [[ -z "$glob" ]] && continue
        # shellcheck disable=SC2053  # the glob must expand as a pattern
        if [[ "$file" == $glob ]]; then ok=1; break; fi
      done <<< "$scope"
      if [[ $ok -eq 0 ]]; then
        report "FAIL [surface] Outside the task's surface: $file"
        fail=1
      fi
    done <<< "$changed"
  fi
else
  report "WARN [surface] TASK_SCOPE_FILE not defined; the surface was not checked."
fi

# 3. Dependencies
deps_hits=$(grep -E "$DEPS_RE" <<< "$changed" || true)
# The ones the human approved with the item need no label (2.26.0): dev's copy of the reader, dev's item file. With "ends"
# none does: aes-vet.mjs looks up what comes in, declared or not, and what it refuses the programmer solves.
covered=""; why=""; vet=""
if [[ -n "$deps_hits" && "$ALLOW_DEPS" != "1" && -n "$SCOPE_PATH" ]] && command -v node >/dev/null; then
  items=(); for sc in "${SCOPES[@]}"; do d=${sc%/*}; items+=("$d/${d##*/}.md"); done
  reader=$(mktemp -d)
  for f in aes-deps.mjs aes-vet.mjs; do git show "$BASE:ci/$f" > "$reader/$f" 2>/dev/null || rm -f "$reader/$f"; done
  # The project's first update to 2.26.0: the base does not have the reader yet.
  [[ -f "$reader/aes-deps.mjs" ]] || cp "$(dirname "$0")/aes-deps.mjs" "$reader/" 2>/dev/null || true
  # From the merge base: what the base got meanwhile is not this task's.
  mb=$(git merge-base "$BASE" HEAD)
  if (( ENDS )) && [[ -f "$reader/aes-vet.mjs" && -f "$reader/aes-deps.mjs" ]]; then
    vet=0; why=$(node "$reader/aes-vet.mjs" "$mb" HEAD "${items[@]}" <<< "$deps_hits" 2>&1) || vet=$?
    (( vet == 0 )) && { covered=1; report "INFO [dependencies] $(head -n1 <<< "$why")."; sed -n '2,$s/^/WARN [dependencies] /p' <<< "$why"; }
  elif [[ -f "$reader/aes-deps.mjs" ]]; then
    if why=$(node "$reader/aes-deps.mjs" "$mb" HEAD "${items[@]}" <<< "$deps_hits" 2>&1); then covered=1; report "INFO [dependencies] $why."; fi
  fi
  rm -rf "$reader"
fi
if [[ -n "$deps_hits" && "$ALLOW_DEPS" != "1" && -z "$covered" ]]; then
  if [[ "$vet" == 1 ]]; then
    # Not a decision for anybody: another version or another package. The role solves it before it ends.
    report "FAIL [dependencies] What comes in is not safe to use. Take the version it names, another package, or the project's own code; no label is needed. Only if none of the three is possible, say it in the report and the human decides:"
    fail=1
  elif [[ "$vet" == 3 ]] && (( pending )); then
    report "PENDING [dependencies] The new packages could not be looked up from here (no network?). It stops nobody here; CI looks them up. Copy this line into the report."
  elif [[ "$vet" == 3 ]]; then
    report "FAIL [dependencies] The new packages could not be looked up. Run this job again; without an answer, the human decides (aes:deps-approved)."
    fail=1
  elif (( pending )); then
    report "PENDING [aes:deps-approved] $LATER"
  else
    report "FAIL [dependencies] Changes in manifests/lockfiles without approval:"
    fail=1
  fi
  report "$deps_hits"
  [[ -z "$why" ]] || while IFS= read -r l; do report "  why: $l"; done <<< "$why"
  # What each manifest changes, line by line (2.19.2, Akashic_finance US-001: a new direct dependency already
  # in Cargo.lock as a transitive one left the lockfile as it was, and the approval did not see it).
  while IFS= read -r mf; do
    [[ "$mf" =~ (\.lock|lock\.json|lock\.yaml|\.sum)$ ]] && continue
    lines=$(git diff -U0 "$BASE"...HEAD -- "$mf" | awk '/^[+-][^+-]/ && ++n<=20')
    [[ -n "$lines" ]] && { report "  $mf:"; while IFS= read -r l; do report "    $l"; done <<< "$lines"; }
  done <<< "$deps_hits"
fi

# 4. Deleted test files
deleted_tests=$(git diff --name-status "$BASE"...HEAD | awk '$1=="D"{print $2}' | grep -iE '(^|/)(tests?|specs?|__tests__)/|[._-](test|spec)s?\.' || true)
if [[ -n "$deleted_tests" ]]; then
  report "FAIL [tests] Test files were deleted:"
  report "$deleted_tests"
  fail=1
fi

# 5. Cheating markers in added lines.
#    Tool-generated code (an <auto-generated> header, e.g. EF migrations)
#    is excluded: the agent did not write its pragmas, and deleting them to pass the control is worse
#    (FL-006). It is excluded ONLY if it is in a Migrations/ folder AND has the header: a header
#    added by hand to another file does not hide it. The excluded files are listed for the verifier.
markers=""; generated=""
while IFS= read -r file; do
  [[ -z "$file" || ! -f "$file" ]] && continue
  if [[ "$file" =~ (^|/)Migrations/ ]] && grep -q '<auto-generated' < <(head -n 5 -- "$file"); then
    generated+="$file"$'\n'; continue
  fi
  hits=$(git diff "$BASE"...HEAD -U0 -- "$file" | grep -E '^\+[^+]' | grep -nE "$MARKERS_RE|$JUSTIFY_RE" || true)
  [[ -n "$hits" ]] && markers+="$file:"$'\n'"$hits"$'\n'
done <<< "$changed"
if [[ -n "$generated" ]]; then
  report "INFO [markers] Generated code excluded from the marker search:"
  report "${generated%$'\n'}"
fi
if [[ -n "$markers" ]]; then
  if (( pending )); then
    report "PENDING [aes:markers-approved] $LATER"
    elif [[ "$ALLOW_MARKERS" == "1" ]]; then
    report "WARN [markers] Markers present but explicitly approved:"
  else
    report "FAIL [markers] Skipping, silencing, swallowed errors or comments justifying a shortcut in added lines (fix the root cause, or the human approves them):"
    fail=1
  fi
  report "${markers%$'\n'}"
fi

# 6. Budgets (2.1 and 2.3, 04 §3): production is a limit, not an estimate; tests and the whole PR
#    are reported and only warn (a limit on tests would push towards writing fewer of them).
#    Read from the tasks' specifications in the base ("**Production budget:** N", "**Test budget:** N").
if [[ -n "$SCOPE_PATH" ]]; then
  # From the merge base, never from the base's tip (2.18.1, Akashic_finance FL-BUG-004-3): when dev moved while
  # the task worked, a two-dot diff counted the lines dev changed as this task's (5, then 6, of a budget of 3).
  # In CI, HEAD is the PR's merge with the base, so its merge base is the base itself: nothing changes there.
  read -r prod tests < <(count_lines "$(git merge-base "$BASE" HEAD 2>/dev/null || echo "$BASE")" HEAD "${generated%$'\n'}")
  budget=$(budget_sum "$PROD_FIELD" "$PROD_SHORT")
  tbudget=$(budget_sum "$TEST_FIELD" "$TEST_SHORT")
  if [[ -n "$budget" ]]; then
    limit=$(( budget + budget * TOLERANCE / 100 ))
    if (( prod > limit )) && [[ "$ALLOW_BUDGET" == "1" ]]; then
      report "WARN [budget] $prod production lines, over the budget of $budget (+$TOLERANCE %), approved by the human."
    elif (( prod > limit && ENDS )); then
      # Nobody is asked (00 §8, 2.26.0): the programmer looks for what can go, once, and says what stays and why.
      IFS=$'\t' read -r was after reviewed < <(budget_review) || true
      if [[ -z "${reviewed:-}" ]]; then
        report "FAIL [budget] $prod production lines, over the budget of $budget (+$TOLERANCE % = $limit). No label and no person: review your own diff once and take out what can go (what the task does not ask for, repetition, an option or a layer nobody uses, what the project or a package it has already does). Do NOT take out validation, authorization, error handling or tests, and do not join lines to count fewer. Run the tests again. Then commit, with this line in the message (if nothing can go, git commit --allow-empty):"
        report "  Budget-Review: ${ids_here%% *}: <what you took out, and why the rest is needed>"
        fail=1
      elif (( (prod - after) * 100 > budget * KEEP )); then
        report "FAIL [budget] $prod production lines, over the budget of $budget: $((prod - after)) more than in the last Budget-Review ($after). Review what came in since, and commit another."
        fail=1
      else
        report "WARN [budget] $prod production lines, over the budget of $budget (+$TOLERANCE % = $limit), reviewed by the programmer ($was before, $after after): $reviewed"
        (( prod > 2 * budget )) && report "WARN [budget] More than double: the orchestrator says in the PR why it is not split."
      fi
    elif (( prod > limit )); then
      if (( pending )); then
        report "PENDING [aes:budget-approved] $prod production lines, over the budget of $budget (+$TOLERANCE % = $limit). $LATER"
      else
        report "FAIL [budget] $prod production lines, over the budget of $budget (+$TOLERANCE % = $limit). Split the task, or the human approves it (aes:budget-approved)."
        fail=1
      fi
    else
      report "INFO [budget] $prod production lines of a budget of $budget."
    fi
  else
    # A T2/T3 task must have one (04 §3): without it the limit did not exist and nobody knew (2.18.2).
    tracks=$(for sc in "${SCOPES[@]}"; do
      git show "$BASE:${sc%.scope}.md" 2>/dev/null | awk '
        !seen && match($0, /\*\*Track:\*\*[[:space:]]*T[0-3]/) {
          print substr($0, RSTART + RLENGTH - 2, 2); seen = 1
        }'
    done | sort -u | paste -sd' ')
    if [[ "$tracks" =~ T[23] ]]; then
      report "FAIL [budget] the task ($tracks) has no production budget the guard can read: \"- **Production budget:** N\" (or \"- **Production:** N\" under a \"## Budget\" heading) in its specification. $prod production lines so far."
      fail=1
    fi
  fi
  if [[ -n "$tbudget" ]]; then
    tlimit=$(( tbudget + tbudget * TOLERANCE / 100 ))
    if (( tests > tlimit )); then
      report "WARN [test-budget] $tests test lines, over the estimate of $tbudget (+$TOLERANCE %). The verifier checks for duplicated or tautological tests; it does not fail."
    else
      report "INFO [test-budget] $tests test lines of an estimate of $tbudget."
    fi
  else
    report "INFO [test-budget] $tests test lines (the task has no test budget)."
  fi
  total=$((prod + tests))
  if (( total > REVIEW_LIMIT )); then
    report "WARN [review-size] $total added lines (production + tests), over the review limit of $REVIEW_LIMIT (AES_REVIEW_LIMIT). Split better in the next item."
  fi
fi

# 7. Migration versions (2.3, 04 §11): two items in parallel that each add a migration with the same
#    version prefix (0003_…) break on integration. A new migration's version must be unique in HEAD.
while IFS= read -r file; do
  [[ "$file" =~ (^|/)[Mm]igrations?/([0-9]+)[_-][^/]*$ ]] || continue
  ver=${BASH_REMATCH[2]}; dir=$(dirname "$file")
  dupes=$(git ls-tree --name-only HEAD -- "$dir/" | grep -E "/${ver}[_-]" | grep -vxF "$file" || true)
  if [[ -n "$dupes" ]]; then
    report "FAIL [migrations] $file repeats the version $ver of: $(paste -sd' ' <<< "$dupes"). Renumber it (a timestamp prefix avoids it with items in parallel)."
    fail=1
  fi
done < <(git diff --name-only --diff-filter=A "$BASE"...HEAD)

# 8. Repeated test helpers (2.6.2, see check_helpers above).
check_helpers "$changed" || fail=1
check_ports "$changed" || fail=1
check_timing "$changed" || fail=1

if [[ $fail -eq 0 ]]; then
  report "AES guard: OK"
fi
exit $fail
