#!/usr/bin/env bash
# AES — The integration train (2.18.0, standard/07 §10.1): several approved PRs into dev together.
#
# Why: with several items in parallel, every merge into dev left the other PRs behind it. Bringing dev in,
# resolving, pushing and running CI again happened once per PR and per merge, and a conflict cost an agent's
# session each time. A team does not keep 19 people idle so that 1 can merge. The train does what a merge
# queue does, without depending on GitHub's plans:
#   1. Each PR is worked, checked and approved on its own branch, as before (its CI, its verifier, the
#      human's approval). With AES_TRAIN=1, the approval no longer merges it: it "boards" (label aes:train),
#      and nobody brings dev into it.
#   2. `build` makes a branch train/<stamp> from dev and merges the boarded PRs that are ready, in order,
#      each as a merge commit "aes-train: <branch> (#N)". Whatever has one right answer resolves itself
#      (aes-resolve.sh: the backlog row by row, the append-only lists, and what git rerere already knows).
#      The rest stops the train with the files and their owners: they resolve them all in one session, in
#      the train's worktree, and `continue` goes on.
#   3. One PR train/<stamp> → dev, one CI: the union of the cars' acceptance plus the full regression
#      (ci/aes-ctx.sh, kind=train). With only automatic resolutions, aes-flow.yml approves it and it merges
#      when green; a resolution by hand is the human's to approve. When it merges, GitHub marks each car's
#      PR as merged (their commits are in dev).
#   4. Red: the failing tests carry their item's tag, which names the car. `drop <N>` rebuilds without it; that
#      PR goes back to its orchestrator.
# Small trains, often: 2 to 4 cars. A huge train piles up conflicts nobody understands.
#
# Usage (an orchestrator's or the human's, from the main checkout):
#   aes-train.sh status                      the boarded PRs, whether each is ready, and the open train
#   aes-train.sh board <N>…                  boards PRs by hand (aes-flow.yml does it on approval)
#   aes-train.sh build [--max K] [--exclude N,…] [--no-push]
#                                            builds the train with the ready cars (K at most, 4 by default)
#   aes-train.sh continue                    after resolving the files `build` listed: commits that car's merge
#                                            and goes on with the rest
#   aes-train.sh drop <N>                    takes a car out (red CI, a change of mind): rebuilds without it
#   aes-train.sh land                        waits for the train's PR to merge, then cleans up (cars' branches,
#                                            labels, worktree)
#   aes-train.sh abandon                     drops the train in progress (worktree, branch, its PR)
# Exit: 0 fine · 1 nothing to do / red · 2 error · 3 stopped on conflicts that need their owners.
set -uo pipefail
root=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
# Multiple orchestrators share the train manifest. Only its writer takes the lock.
if [[ ${1:-status} != status && ${AES_LOCK_HELD_train:-} != 1 ]]; then
  exec bash "$root/.claude/scripts/aes-lock.sh" train -- bash "$0" "$@"
fi
gh() { bash "$root/.claude/scripts/agent-gh.sh" "$@"; }
slug=$(git -C "$root" remote get-url origin | sed -nE 's#.*github\.com[:/]([^/]+/[^/.]+)(\.git)?$#\1#p')
state="$root/.aes/train/state"
mkdir -p "$root/.aes/train"
LABEL=aes:train
die() { echo "✗ $*" >&2; exit 2; }
lang=$(sed -nE 's/^AES_LANG="?([a-z]+)"?.*/\1/p' "$root/.claude/aes.env" 2>/dev/null | head -n1)
say() { if [[ $lang == es ]]; then printf '%s' "$2"; else printf '%s' "$1"; fi; }

# --- Cars -------------------------------------------------------------------------------------------
# A car is ready when: approved (no "changes requested"), its own CI green on its head (aes/verifier aside),
# and, if it is a task, the verifier's PASS on its head. A conflict with dev does not stop it: the train
# resolves that.
check_state() {  # check_state <sha> → ok | red | running
  local out
  out=$( { gh api "repos/$slug/commits/$1/check-runs?per_page=100" --jq '.check_runs[] |
             [(if .status != "completed" then "running" elif (.conclusion == "success" or .conclusion == "skipped" or .conclusion == "neutral") then "ok" else "red" end), .name] | @tsv'
           gh api "repos/$slug/commits/$1/status" --jq '.statuses[] | select(.context != "aes/verifier") |
             [(if .state == "success" then "ok" elif .state == "pending" then "running" else "red" end), .context] | @tsv'; } 2>/dev/null \
         | awk -F'\t' '!seen[$2]++')
  if [[ -z "$out" ]] || grep -q '^running' <<< "$out"; then echo running
  elif grep -q '^red' <<< "$out"; then echo red; else echo ok; fi
}
verifier_state() { gh api "repos/$slug/commits/$1/status" --jq '[.statuses[] | select(.context == "aes/verifier")][0].state // ""' 2>/dev/null; }
approved() {
  gh api "repos/$slug/pulls/$1/reviews?per_page=100" \
    --jq '[group_by(.user.login)[] | map(select(.state != "COMMENTED")) | last | select(. != null) | .state] | (index("APPROVED") != null) and (index("CHANGES_REQUESTED") == null)' 2>/dev/null
}
# One line per boarded PR: <N>\t<branch>\t<head sha>\t<ready|why not>
cars() {
  local n ref sha why
  while IFS=$'\t' read -r n ref sha; do
    [[ -z "$n" ]] && continue
    why=""
    [[ "$(approved "$n")" == true ]] || why="not approved"
    [[ -z "$why" && "$(check_state "$sha")" != ok ]] && why="its CI is not green yet"
    [[ -z "$why" && $ref == task/* && "$(verifier_state "$sha")" != success ]] && why="no verifier PASS on its head"
    printf '%s\t%s\t%s\t%s\n' "$n" "$ref" "$sha" "${why:-ready}"
  done < <(gh pr list --base dev --state open --label "$LABEL" --json number,headRefName,headRefOid \
             --jq 'sort_by(.number)[] | select(.headRefName | startswith("train/") | not) | [.number, .headRefName, .headRefOid] | @tsv')
}
open_train() { gh pr list --base dev --state open --json number,headRefName --jq '.[] | select(.headRefName | startswith("train/")) | "\(.number)\t\(.headRefName)"' | head -n1; }

# --- The state of a train being built (one at a time) -------------------------------------------------
# state: branch=… wt=… base=… then one line per car: car <N> <branch> <sha> <done|pending|current> [manual]
st_get() { sed -n "s/^$1=//p" "$state" 2>/dev/null; }
st_cars() { awk '$1 == "car"' "$state" 2>/dev/null; }
st_mark() {  # st_mark <N> <status> [manual]
  awk -v n="$1" -v s="$2" -v m="${3:-}" '$1 == "car" && $2 == n { $5 = s; if (m != "") $6 = m } { print }' "$state" > "$state.tmp" && mv "$state.tmp" "$state"
}

# Files the last merge (HEAD) changed beyond git's own merge, other than the automatic ones.
byhand() {
  local wt=$1 t union_re
  union_re=$(sed -nE 's/^AES_UNION_RE="?([^"]*)"?.*/\1/p' "$root/.claude/aes.env" 2>/dev/null | tail -n1)
  t=$(git -C "$wt" merge-tree --write-tree HEAD^1 HEAD^2 2>/dev/null | head -n1)
  git -C "$wt" diff --name-only "$t" HEAD | { grep -vE "^docs/backlog\.md$|${union_re:-^(specs/active-stories\.txt|docs/(harness-findings|feature-map)\.md)$}" || true; }
}

merge_cars() {  # merges every pending car of the state; stops (exit 3) on a conflict that needs its owner
  local wt n ref sha st left owners f
  wt=$(st_get wt)
  while read -r _ n ref sha st _; do
    [[ $st == "done" ]] && continue
    st_mark "$n" current
    git -C "$root" fetch -q origin "$ref" 2>/dev/null || git -C "$root" fetch -q origin "pull/$n/head" 2>/dev/null
    if git -C "$wt" merge --no-ff -q -m "aes-train: $ref (#$n)" "$sha" >/dev/null 2>&1; then
      st_mark "$n" "done"; echo "✓ #$n $ref"; continue
    fi
    left=$(bash "$root/.claude/scripts/aes-resolve.sh" "$wt")
    if [[ -z "$left" ]]; then
      if git -C "$wt" commit -q --no-edit; then
        # rerere may have replayed a resolution of code: that one is still the human's to look at (aes-flow.yml
        # approves only the backlog and the append-only lists by itself).
        if [[ -n "$(byhand "$wt")" ]]; then st_mark "$n" "done" manual; echo "✓ #$n $ref (a known resolution replayed by rerere: $(byhand "$wt" | paste -sd' '))"
        else st_mark "$n" "done" auto; echo "✓ #$n $ref (resolved by itself)"; fi
        continue
      fi
      die "could not commit the merge of #$n."
    fi
    # What needs a person: each file with its owner, and which car (already on the train) touched it too.
    printf '%s\n' "$left" | cut -f1 > "$root/.aes/train/scope"
    echo "✗ #$n $ref conflicts with what the train already has. To resolve, in the train's worktree:"
    echo "  $wt"
    owners=""
    while IFS=$'\t' read -r f who; do
      other=$(git -C "$wt" log --first-parent --format=%s "$(st_get base)..HEAD" -- "$f" 2>/dev/null | sed -nE 's/^aes-train: ([^ ]+) \(#([0-9]+)\)$/#\2 \1/p' | paste -sd',' | sed 's/,/, /g')
      echo "  $f — $who${other:+ (also changed by $other)}"
      owners+=" $who"
    done <<< "$left"
    echo "Resolve them in ONE session per owner, keeping what both sides meant (each PR was approved as it is):"
    [[ $owners == *programmer* ]] && echo "  programmer: aes-wt.sh delegate $(st_get branch), brief T1 (aes-cycle references/train.md): only the files above"
    [[ $owners == *qa* ]] && echo "  qa: the files under tests/acceptance/, same brief"
    [[ $owners == *orchestrator* ]] && echo "  you: the files under docs/ and specs/"
    echo "Then: bash .claude/scripts/aes-train.sh continue   (each resolution is recorded: git rerere will not ask again)"
    exit 3
  done < <(st_cars)
  rm -f "$root/.aes/train/scope"
  return 0
}

publish() {  # pushes the train and opens (or updates) its PR
  local branch wt body list manual n ref st m nopush=${1:-0}
  branch=$(st_get branch); wt=$(st_get wt)
  list=""; manual=""
  while read -r _ n ref _ st m; do
    list+="- #$n \`$ref\`${m:+ — $m}"$'\n'
    [[ $m == manual ]] && manual+=" #$n"
  done < <(st_cars)
  if (( nopush )); then echo "Train built in $wt (not pushed: --no-push)."; return 0; fi
  git -C "$wt" push -q -u origin "HEAD:$branch" || die "git push of $branch failed."
  body="$(say "Integration train (AES 07 §10.1): these approved PRs, merged into \`dev\` together, with one CI run." "Tren de integración (AES 07 §10.1): estos PR aprobados, juntos a \`dev\`, con una sola corrida de CI.")"$'\n\n'"$list"
  if [[ -n $manual ]]; then
    body+=$'\n'"$(say "**Resolved by hand:**$manual. Review those merge commits (\`git show --cc\`): this train needs your approval." "**Resueltos a mano:**$manual. Revisa esos commits de merge (\`git show --cc\`): este tren necesita tu aprobación.")"
  else
    body+=$'\n'"$(say "Only automatic resolutions (backlog by rows, lists, rerere): the flow approves it and it merges when CI is green." "Solo resoluciones automáticas (backlog por filas, listas, rerere): lo aprueba el flujo y se combina cuando la CI esté en verde.")"
  fi
  n=$(gh pr list --head "$branch" --state open --json number --jq '.[0].number // ""')
  if [[ -n $n ]]; then gh pr edit "$n" --body "$body" >/dev/null
  else n=$(gh pr create --base dev --head "$branch" --title "train: $(st_cars | awk '{printf "%s#%s", (NR>1?" ":""), $2}')" --body "$body" | sed -nE 's#.*/pull/([0-9]+).*#\1#p'); fi
  echo "✓ Train PR #$n ($branch). Wait for it: bash .claude/scripts/aes-train.sh land"
}

build() {
  local max=4 exclude="" nopush=0 a branch wt picked=0 n ref sha why
  while (( $# )); do case "$1" in
    --max) max=$2; shift 2 ;; --exclude) exclude=",$2,"; shift 2 ;; --no-push) nopush=1; shift ;;
    *) die "unknown option $1" ;; esac; done
  [[ -s "$state" ]] && die "a train is already being built ($(st_get branch)): continue, or abandon it."
  a=$(open_train); [[ -n $a ]] && die "train PR #${a%%$'\t'*} is still open: land it (or drop/abandon) before another one."
  git -C "$root" config rerere.enabled true; git -C "$root" config rerere.autoupdate true
  git -C "$root" fetch -q origin dev || die "could not fetch origin/dev."
  branch="train/$(date -u +%Y%m%d-%H%M%S)"
  { echo "branch=$branch"; echo "base=$(git -C "$root" rev-parse origin/dev)"; } > "$state"
  while IFS=$'\t' read -r n ref sha why; do
    if [[ $exclude == *",$n,"* ]]; then echo "  #$n $ref: excluded"; continue; fi
    if [[ $why != ready ]]; then echo "  #$n $ref: waits ($why)"; continue; fi
    (( picked < max )) || { echo "  #$n $ref: next train (--max $max)"; continue; }
    echo "car $n $ref $sha pending" >> "$state"; picked=$((picked + 1))
  done < <(cars)
  if (( picked == 0 )); then rm -f "$state"; echo "No boarded PR is ready: nothing to build."; exit 1; fi
  wt=$(bash "$root/.claude/scripts/aes-wt.sh" open "$branch" origin/dev) || { rm -f "$state"; die "could not open the train's worktree."; }
  echo "wt=$wt" >> "$state"
  echo "Train $branch with $picked car(s):"
  merge_cars
  publish "$nopush"
}

cmd=${1:-status}; shift || true
case "$cmd" in
  status)
    t=$(open_train); [[ -n $t ]] && echo "Open train: PR #${t%%$'\t'*} (${t#*$'\t'})"
    [[ -s "$state" ]] && { echo "Being built: $(st_get branch)"; st_cars | awk '{print "  #" $2 " " $3 ": " $5 ($6 ? " (" $6 ")" : "")}'; }
    out=$(cars)
    if [[ -z "$out" ]]; then echo "No PR has boarded (label $LABEL)."; exit 0; fi
    echo "Boarded:"; awk -F'\t' '{ printf "  #%s %s: %s\n", $1, $2, $4 }' <<< "$out" ;;
  board)
    (( $# )) || die "usage: aes-train.sh board <N>…"
    gh label create "$LABEL" --color 0E8A16 --description "Approved: merges into dev with the next train (AES 07 §10.1)" --force >/dev/null 2>&1 || true
    for n in "$@"; do gh pr edit "$n" --add-label "$LABEL" >/dev/null && echo "✓ #$n boarded."; done ;;
  build) build "$@" ;;
  continue)
    [[ -s "$state" ]] || die "no train is being built."
    wt=$(st_get wt); n=$(st_cars | awk '$5 == "current" {print $2}')
    [[ -n $n ]] || die "no car is waiting for a resolution."
    if [[ -f "$root/.aes/train/scope" ]]; then
      while IFS= read -r f; do
        grep -qE '^(<<<<<<<|=======|>>>>>>>)( |$)' "$wt/$f" 2>/dev/null && die "$f still has conflict markers."
        git -C "$wt" add -- "$f"
      done < "$root/.aes/train/scope"
    fi
    [[ -z "$(git -C "$wt" diff --name-only --diff-filter=U)" ]] || die "files still in conflict: $(git -C "$wt" diff --name-only --diff-filter=U | paste -sd' ')"
    # The role may have committed the merge already; otherwise, here.
    if git -C "$wt" rev-parse -q --verify MERGE_HEAD >/dev/null; then
      git -C "$wt" commit -q --no-edit || die "could not commit the merge of #$n."
    fi
    st_mark "$n" "done" manual; echo "✓ #$n resolved by hand (recorded by rerere)."
    merge_cars; publish 0 ;;
  drop)
    n=${1:?usage: aes-train.sh drop <N>}
    gh pr edit "$n" --remove-label "$LABEL" >/dev/null 2>&1 || true
    h=$(gh api "repos/$slug/pulls/$n" --jq '.head.sha[0:12]' 2>/dev/null)
    gh pr comment "$n" --body "<!-- aes-flow:train-dropped-$h -->"$'\n'"$(say "Taken off the train (AES 07 §10.1): the train's CI failed with this PR on it, or it was dropped. Its orchestrator looks at it with \`dev\` once the train merges, and boards it again." "Bajado del tren (AES 07 §10.1): la CI del tren falló con este PR, o se bajó a mano. Su orquestador lo revisa con \`dev\` cuando el tren se combine, y lo vuelve a subir.")" >/dev/null 2>&1 || true
    rest=$(st_cars | awk -v n="$n" '$2 != n {print $2}' | paste -sd,)
    # A train the flow built (2.20.0) has no state here: closing its PR is enough, and the flow builds the next
    # one with the rest by itself.
    if [[ ! -s "$state" ]]; then
      t=$(open_train); [[ -n $t ]] && gh pr close "${t%%$'\t'*}" --delete-branch >/dev/null 2>&1
      gh workflow run aes-flow.yml --ref dev >/dev/null 2>&1 || true
      echo "#$n is off the train; the flow builds the next one with the rest."; exit 0
    fi
    bash "$0" abandon >/dev/null
    echo "#$n is off the train. Rebuilding with the rest…"
    [[ -n $rest ]] && exec bash "$0" build --exclude "$n" ;;
  land)
    t=$(open_train); [[ -n $t ]] || die "no open train."
    n=${t%%$'\t'*}
    bash "$root/.claude/scripts/aes-ci.sh" "$n" --merged; rc=$?
    (( rc == 0 )) || { echo "The train is not merged (exit $rc): red → find the car by the failing tests' tag, then drop <N>."; exit 1; }
    git -C "$root" fetch -q --prune origin
    while read -r _ c ref _; do
      gh pr edit "$c" --remove-label "$LABEL" >/dev/null 2>&1 || true
      git -C "$root" merge-base --is-ancestor "origin/$ref" origin/dev 2>/dev/null && git -C "$root" push -q origin --delete "$ref" 2>/dev/null
      echo "✓ #$c $ref is in dev."
    done < <(st_cars)
    br=$(st_get branch); bash "$root/.claude/scripts/aes-wt.sh" close "$br" >/dev/null 2>&1 || true
    git -C "$root" push -q origin --delete "$br" 2>/dev/null || true
    rm -f "$state" "$root/.aes/train/scope"
    echo "✓ Train landed. Each car's orchestrator goes on (aes-ci.sh --merged sees its PR merged)." ;;
  abandon)
    br=$(st_get branch)
    t=$(open_train); [[ -n $t ]] && gh pr close "${t%%$'\t'*}" --delete-branch >/dev/null 2>&1
    if [[ -n $br ]]; then
      wt=$(st_get wt); [[ -n $wt ]] && git -C "$wt" merge --abort 2>/dev/null
      bash "$root/.claude/scripts/aes-wt.sh" close "$br" >/dev/null 2>&1 || git -C "$root" worktree remove --force "$wt" 2>/dev/null
      git -C "$root" branch -D "$br" >/dev/null 2>&1
    fi
    rm -f "$state" "$root/.aes/train/scope"; echo "Train abandoned; the cars keep their label and board the next one." ;;
  *) sed -n '2,/^set -uo/p' "$0" | sed '$d'; exit 2 ;;
esac
