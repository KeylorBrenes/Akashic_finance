#!/usr/bin/env bash
# AES — Waits for a PR's CI and says whether it is green (2.7.4), leaving out "aes/verifier".
# "aes/verifier" is the verifier's result (aes-verified.sh): on a task PR it stays pending until the verifier
# reports, and the verifier is delegated only after CI is green. `gh pr checks --watch` waits for every check,
# that one included, so it never ended on a task PR. This one waits for the rest.
#
# It watches the PR's current head: if a new commit arrives while it waits, it starts over on that one.
# At the end it prints the head commit and the link of each check, which the verifier's delegation needs.
#
# Usage: bash .claude/scripts/aes-ci.sh <PR number> [--once|--merged] [--interval <s>] [--timeout <min>]
#   (--merged, exit 5: on board of the integration train for 15 min and no train was built: build it)
#   --once     report the current state without waiting (exit 3 if something is still running)
#   --merged   after a green CI, keep waiting until the PR merges (the human's approval and auto-merge):
#              exit 0 when it is in. Run it in the background after asking for an approval, so the cycle
#              goes on by itself when it merges (2.9.3). 180 min by default.
# Exit: 0 green · 1 red · 2 timed out · 3 still running (--once) · 4 the PR conflicts with its base (2.9.2:
#   GitHub runs no workflow on it, so its checks wait forever; `bash .claude/scripts/aes-sync.sh <branch>`)
set -uo pipefail
pr=${1:?Usage: aes-ci.sh <PR number> [--once] [--interval <s>] [--timeout <min>]}; shift
once=0; merged=0; interval=20; timeout=60
while (( $# )); do
  case "$1" in
    --once) once=1 ;;
    --merged) merged=1; timeout=180 ;;
    --interval) interval=$2; shift ;;
    --timeout) timeout=$2; shift ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done
root=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
gh() { bash "$root/.claude/scripts/agent-gh.sh" "$@"; }
slug=$(git -C "$root" remote get-url origin | sed -nE 's#.*github\.com[:/]([^/]+/[^/.]+)(\.git)?$#\1#p')
skip=aes/verifier
ignore_re=$(sed -nE 's/^AES_CI_IGNORE="?([^"]*)"?.*/\1/p' "$root/.claude/aes.env" 2>/dev/null | tail -n1)
deadline=$(( $(date +%s) + timeout * 60 ))

# One line per check: <state>\t<name>\t<link>, state = ok | red | running.
checks() {  # checks <sha>
  gh api "repos/$slug/commits/$1/check-runs?per_page=100" --jq '.check_runs[] |
    [(if .status != "completed" then "running"
      elif (.conclusion == "success" or .conclusion == "skipped" or .conclusion == "neutral") then "ok"
      else "red" end), .name, .html_url] | @tsv'
  gh api "repos/$slug/commits/$1/status" --jq '.statuses[] | select(.context != "'"$skip"'") |
    [(if .state == "success" then "ok" elif .state == "pending" then "running" else "red" end),
     .context, (.target_url // "")] | @tsv'
  # 2.18.1 (Akashic_finance #22): a workflow that is queued or running may have no check run yet, and the
  # checks above then said "green" with only aes-flow listed. The PR's own CI counts while it runs: the
  # workflows a push or the PR started. Not the ones that wait for something after CI (an approval of an
  # environment, a review, the verifier's status, a label): waiting for those would never launch the
  # verifier. AES_CI_IGNORE (a regex of workflow names, in .claude/aes.env) leaves out any other one.
  gh api "repos/$slug/actions/runs?head_sha=$1&per_page=100" --jq '.workflow_runs[]
    | select(.status != "completed" and .status != "waiting" and .status != "action_required")
    | select(.event == "pull_request" or .event == "pull_request_target" or .event == "push")
    | ["running", ("workflow " + .name), .html_url] | @tsv' \
    | { if [[ -n $ignore_re ]]; then awk -F'\t' -v re="$ignore_re" '!($2 ~ ("^workflow (" re ")$"))'; else cat; fi; }
  # …and every check the branch requires, while it has not appeared (aes/verifier aside: it is the
  # verifier's own result, recorded after it reports).
  local need c
  need=$(gh api "repos/$slug/rules/branches/$base" --jq '.[] | select(.type == "required_status_checks") | .parameters.required_status_checks[].context' 2>/dev/null)
  while IFS= read -r c; do
    [[ -z $c || $c == "$skip" ]] && continue
    gh api "repos/$slug/commits/$1/check-runs?check_name=$(jq -rn --arg c "$c" '$c|@uri')" --jq '.total_count' 2>/dev/null | grep -qvx 0 && continue
    gh api "repos/$slug/commits/$1/status" --jq "[.statuses[] | select(.context == \"${c//\"/}\")] | length" 2>/dev/null | grep -qvx 0 && continue
    printf 'running\t%s (required, not started yet)\t\n' "$c"
  done <<< "$need"
}

last=""; said=""
while :; do
  if ! info=$(gh api "repos/$slug/pulls/$pr" --jq '"\(.head.sha) \(.mergeable) \(.head.ref) \(.base.ref) \(.state) \(.merged)"' 2>&1); then echo "✗ PR #$pr: $info" >&2; exit 2; fi
  read -r sha mergeable head base state is_merged <<< "$info"
  [[ $is_merged == true ]] && { echo "✓ #$pr ($head) is merged into $base."; exit 0; }
  [[ $state == closed ]] && { echo "#$pr is closed without merging."; exit 2; }
  # Just after a push GitHub can answer with the previous commit for some seconds: its result is not this one's.
  pushed=$(git -C "$root" rev-parse -q --verify "refs/remotes/origin/$head" || true)
  if [[ -n $pushed && $pushed != "$sha" ]] && (( SECONDS < 120 )) && git -C "$root" merge-base --is-ancestor "$sha" "$pushed" 2>/dev/null; then
    echo "GitHub does not show the last push yet (${pushed:0:7}; it says ${sha:0:7})."; (( once )) && exit 3; sleep 5; continue
  fi
  # A PR in conflict gets no CI at all ("Checks awaiting conflict resolution"): say so now, not in an hour.
  if [[ $mergeable == false ]]; then
    echo "✗ #$pr ($head) conflicts with $base: GitHub runs no CI on it until that is resolved."
    git -C "$root" fetch -q origin "$base" "$head" 2>/dev/null
    git -C "$root" merge-tree --write-tree --name-only --no-messages "origin/$base" "origin/$head" 2>/dev/null | tail -n +2 | sed '/^$/d; s/^/  /'
    echo "  bash .claude/scripts/aes-sync.sh $head   (it keeps both sides' rows in the usual lists; the rest goes to its owner)"
    exit 4
  fi
  [[ "$sha" != "$last" && -n "$last" ]] && echo "New commit on #$pr (${sha:0:7}): starting over."
  last=$sha
  if ! out=$(checks "$sha"); then
    echo "  (could not read the checks of ${sha:0:7}; trying again)" >&2; (( once )) && exit 2; sleep "$interval"; continue
  fi
  # The same check can appear twice (a re-run): its last line, which the API lists first, counts.
  out=$(awk -F'\t' '!seen[$2]++' <<< "$out")
  # The job checks red (2.22.0): CI is red whatever the second review still says, so it is known now, not when
  # the review ends. Only that job: it has no dependencies, so its newest run always exists, and an older red
  # of the same commit (a label re-runs CI) cannot be mistaken for this run's.
  if grep -q $'^red\tchecks\t' <<< "$out"; then
    echo "#$pr on ${sha:0:7} ($sha):"
    awk -F'\t' '{ printf "  %-4s %s  %s\n", ($1 == "ok" ? "ok" : ($1 == "red" ? "RED" : "...")), $2, $3 }' <<< "$out"
    echo "CI red: the job checks failed (the rest may still be running; it does not change that)."; exit 1
  fi
  if [[ -n "$out" ]] && ! grep -q '^running' <<< "$out"; then
    [[ "$said" == "$sha" ]] || echo "#$pr on ${sha:0:7} ($sha):"
    [[ "$said" == "$sha" ]] || awk -F'\t' '{ printf "  %-4s %s  %s\n", ($1 == "ok" ? "ok" : "RED"), $2, $3 }' <<< "$out"
    if grep -q '^red' <<< "$out"; then echo "CI red (aes/verifier left out: it is the verifier's own result)."; exit 1; fi
    if (( merged )); then
      [[ "$said" == "$sha" ]] || { echo "CI green on ${sha:0:7}; waiting for the approval and the merge…"; said=$sha; }
      # On board (AES_TRAIN=1): since 2.20.0 aes-flow.yml builds the train by itself. Exit 5 only if no train has
      # appeared after AES_TRAIN_WAIT minutes (15) with this PR on board: the flow could not (no app, an older
      # dev), so the orchestrator builds it (aes-train.sh build), instead of waiting for ever (Akashic_finance SP-001).
      if gh api "repos/$slug/issues/$pr/labels" --jq '[.[].name] | index("aes:train") != null' 2>/dev/null | grep -qx true \
         && [[ -z "$(gh pr list --base "$base" --state open --json headRefName --jq '.[] | select(.headRefName | startswith("train/")) | .headRefName' 2>/dev/null)" ]]; then
        boarded_since=${boarded_since:-$SECONDS}
        if (( SECONDS - boarded_since >= ${AES_TRAIN_WAIT:-15} * 60 )); then
          echo "#$pr has been on board (aes:train) for ${AES_TRAIN_WAIT:-15} min and no train was built: bash .claude/scripts/aes-train.sh build, then aes-train.sh land."
          exit 5
        fi
      else boarded_since=""
      fi
      sleep "$(( interval > 30 ? interval : 30 ))"; continue
    fi
    echo "CI green (aes/verifier left out: it waits for the verifier)."; exit 0
  fi
  if (( once )); then
    echo "#$pr on ${sha:0:7}: CI still running."; [[ -n "$out" ]] && awk -F'\t' '$1 == "running" { print "  ...  " $2 }' <<< "$out"; exit 3
  fi
  if (( $(date +%s) > deadline )); then
    echo "✗ #$pr: CI did not finish in $timeout min (${sha:0:7})." >&2
    [[ -n "$out" ]] && awk -F'\t' '$1 == "running" { print "  ...  " $2 }' <<< "$out" >&2
    exit 2
  fi
  sleep "$interval"
done
