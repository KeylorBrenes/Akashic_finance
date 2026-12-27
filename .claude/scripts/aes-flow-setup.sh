#!/usr/bin/env bash
# AES — Sets up the flow of PRs on GitHub (2.7, standard/07 §10): your approval merges by itself, open PRs
# stay up to date, and the merge queue when the repository has one. Run it yourself (it needs an admin's gh
# session); setup-repo.sh runs it for new projects, and the 2.7.0 update asks you to run it once. It can be
# run again: each step checks first.
#
#   1. the repository allows automatic merge and "Update branch", and deletes merged branches;
#   2. the approval rulesets keep an approval when only the target moved: AES drops it itself when the PR's
#      own changes are new (ci/aes-own-diff.sh), instead of GitHub dropping it on every update; and the CI
#      ruleset does not require "up to date before merging" (2.7.1): aes-flow.yml updates only the PRs
#      whose files overlap what reached the branch, instead of every PR after every merge; and it requires
#      "aes/verifier" (2.7.2), so a task merges only with the verifier's PASS, not even by hand;
#   3. the merge queue: only an organization's repository can have one. If this one is an organization's,
#      it turns the queue on for dev (if GitHub's plan allows it); if not, aes-flow.yml keeps the branches
#      up to date. aes-flow.yml detects the queue on each run, so the two never act at once, and moving the
#      repository to an organization is: transfer it, run this again;
#   4. the agents' app in CI (variable AES_APP_ID, secret AES_APP_PRIVATE_KEY), so that what it merges or
#      updates starts the CI (GitHub Actions' own token does not). Asks before uploading the key;
#   5. the aes:conflict label;
#   6. with --plan (2.11.0): technical amendments merge by themselves. A spec/ PR that changes only an item's
#      plan (plan.md, TASK-*.md, *.scope) is approved by aes-flow.yml. It sets AES_AUTOMERGE_PLAN=1, lets
#      GitHub Actions approve PRs, and checks that CODEOWNERS leaves those files without an owner.
#      --no-plan turns it off.
#   7. with --train (2.18.0): the integration train (07 §10.1). An approved PR into dev boards (aes:train) and merges
#      with others through aes-train.sh; it sets AES_TRAIN=1 and lets GitHub Actions approve PRs (a train with only
#      automatic resolutions). --no-train turns it off. Since 2.20.0 the flow builds the trains by itself.
#   8. with --t0 (2.20.0): a T0 with no behaviour merges by itself. A chore/ PR into dev with no code line, no
#      manifest, no protected path and no migration (docs, a lockfile within its ranges) is approved by
#      aes-flow.yml. It sets AES_AUTOMERGE_T0=1 and lets GitHub Actions approve PRs. --no-t0 turns it off.
#      (AES_APPROVALS="ends", 2.26.0, turns 6 and 8 on without the variables, and the tasks too: aes-approvals.sh.)
#      aes-trust.mjs says when the track record supports it; a revert or an escaped defect is the cue to turn it off.
#
# Usage: bash .claude/scripts/aes-flow-setup.sh [--repo owner/name] [--yes] [--no-queue] [--plan|--no-plan] [--train|--no-train] [--t0|--no-t0] [--dry-run]
set -uo pipefail
repo=""; yes=0; no_queue=0; dry=0; plan=""; train=""; t0=""
while (( $# )); do
  case "$1" in
    --repo) repo=$2; shift ;;
    --yes) yes=1 ;;
    --no-queue) no_queue=1 ;;
    --dry-run) dry=1 ;;
    --plan) plan=on ;;
    --no-plan) plan=off ;;
    --train) train=on ;;
    --no-train) train=off ;;
    --t0) t0=on ;;
    --no-t0) t0=off ;;
    -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done
root=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
if [[ -z "$repo" ]]; then
  repo=$(git -C "$root" remote get-url origin 2>/dev/null | sed -nE 's#.*github\.com[:/]([^/]+/[^/.]+)(\.git)?$#\1#p')
fi
[[ -n "$repo" ]] || { echo "✗ which repository? --repo owner/name" >&2; exit 2; }

G=$'\e[32m'; Y=$'\e[33m'; R=$'\e[31m'; Z=$'\e[0m'; [[ -t 1 ]] || { G=""; Y=""; R=""; Z=""; }
n=0; step() { n=$((n + 1)); printf '[%d/6] %s\n' "$n" "$1"; }
ok()   { printf '      %s✓%s %s\n' "$G" "$Z" "$1"; }
warn() { printf '      %s⚠%s %s\n' "$Y" "$Z" "$1"; }
bad()  { printf '      %s✗%s %s\n' "$R" "$Z" "$1"; }
run()  { if (( dry )); then printf '      [dry-run] %s\n' "$*"; else "$@"; fi; }

if ! { command -v gh >/dev/null && gh auth status >/dev/null 2>&1; }; then bad "gh is not installed or has no session: gh auth login"; exit 1; fi
info=$(gh api "repos/$repo" 2>/dev/null) || { bad "$repo cannot be read with your gh session"; exit 1; }
[[ "$(jq -r '.permissions.admin' <<< "$info")" == true ]] || { bad "your session is not an admin of $repo (the settings and rulesets need it)"; exit 1; }
owner_type=$(jq -r '.owner.type' <<< "$info")

step "Repository settings"
if run gh api -X PATCH "repos/$repo" -F allow_auto_merge=true -F allow_update_branch=true -F delete_branch_on_merge=true --silent; then
  ok "automatic merge, \"Update branch\" and deleting merged branches: on"
else bad "the settings could not be changed"; fi

step "Approvals that hold while the PR's own changes are the same; no \"up to date\" rule"
changed=0
while read -r id; do
  [[ -n "$id" ]] || continue
  rs=$(gh api "repos/$repo/rulesets/$id")
  # "Require branches to be up to date" (strict) is off too (2.7.1): with several PRs open, every merge
  # restarted the CI of all the others, one after another (10 PRs: 9 CI runs in a row). aes-flow.yml
  # updates only the PRs whose own files overlap what reached the branch; the rest keep their green CI.
  # And "aes/verifier" required next to "aes" (2.7.2): a task merges only with the verifier's PASS, not
  # even by hand (aes-todo #73 was merged by hand while the verifier was working).
  if jq -e '[.rules[] | (select(.type == "pull_request") | .parameters.dismiss_stale_reviews_on_push), (select(.type == "required_status_checks") | .parameters.strict_required_status_checks_policy), (select(.type == "required_status_checks") | ([.parameters.required_status_checks[].context] | index("aes") != null and index("aes/verifier") == null))] | any' <<< "$rs" >/dev/null; then
    body=$(jq '{name, target, enforcement, conditions, bypass_actors, rules: [.rules[] | if .type == "pull_request" then .parameters.dismiss_stale_reviews_on_push = false elif .type == "required_status_checks" then (.parameters.strict_required_status_checks_policy = false | if ([.parameters.required_status_checks[].context] | index("aes") != null and index("aes/verifier") == null) then .parameters.required_status_checks += [{"context":"aes/verifier"}] else . end) else . end]}' <<< "$rs")
    run gh api -X PUT "repos/$repo/rulesets/$id" --input - --silent <<< "$body" && changed=$((changed + 1))
  fi
done < <(gh api "repos/$repo/rulesets" --jq '.[].id' 2>/dev/null)
ok "$changed ruleset(s) changed: AES drops an approval when the PR's own changes are new (ci/aes-own-diff.sh), and updates a PR only when its files overlap what reached the branch (aes-flow.yml)"

# The open PRs of before: "aes/verifier" on their heads, so the new required check does not hold them.
while read -r n ref sha; do
  [[ -n "$n" ]] || continue
  if [[ $ref == task/* ]]; then st=pending; d="Waiting for the verifier's PASS (AES 06 §8)"; else st=success; d="Not a task: no verifier (AES 06 §8)"; fi
  cur=$(gh api "repos/$repo/commits/$sha/status" --jq '[.statuses[] | select(.context == "aes/verifier")][0].state // ""' 2>/dev/null)
  [[ -n "$cur" ]] && continue
  run gh api "repos/$repo/statuses/$sha" -f state="$st" -f context=aes/verifier -f description="$d" --silent && echo "        #$n: aes/verifier = $st"
done < <(gh api "repos/$repo/pulls?state=open&per_page=100" --jq '.[] | "\(.number) \(.head.ref) \(.head.sha)"' 2>/dev/null)

step "Merge queue"
has_queue=$(gh api "repos/$repo/rules/branches/dev" --jq '[.[].type] | index("merge_queue") != null' 2>/dev/null || echo false)
if [[ "$has_queue" == true ]]; then
  ok "dev already has a merge queue: it checks each PR with what is ahead of it; aes-flow.yml does not update branches"
elif [[ "$owner_type" != Organization ]]; then
  ok "$repo belongs to a user: GitHub offers the merge queue only to organizations' repositories. aes-flow.yml keeps the open PRs up to date instead"
  echo "        (if you move it to an organization: transfer it, then run this again)"
elif (( no_queue )); then
  ok "--no-queue: aes-flow.yml keeps the open PRs up to date"
else
  queue_rule='{"name":"aes-merge-queue","target":"branch","enforcement":"active",
    "conditions":{"ref_name":{"include":["refs/heads/dev"],"exclude":[]}},
    "rules":[{"type":"merge_queue","parameters":{"merge_method":"MERGE","grouping_strategy":"ALLGREEN",
      "max_entries_to_build":5,"min_entries_to_merge":1,"max_entries_to_merge":5,
      "min_entries_to_merge_wait_minutes":1,"check_response_timeout_minutes":60}}]}'
  if run gh api -X POST "repos/$repo/rulesets" --input - --silent <<< "$queue_rule" 2>/tmp/aes-queue.err; then
    ok "merge queue on dev (ruleset aes-merge-queue): approving a PR puts it in the queue"
  else
    warn "GitHub did not accept the merge queue ($(head -c 160 /tmp/aes-queue.err)); private repositories need GitHub Enterprise Cloud. aes-flow.yml keeps the open PRs up to date instead"
  fi
fi

step "The agents' app in CI"
settings="$root/.claude/settings.local.json"
app_id=""; key=""
if [[ -f "$settings" ]]; then
  app_id=$(jq -r '.env.AES_APP_ID // empty' "$settings"); key=$(jq -r '.env.AES_APP_PRIVATE_KEY // empty' "$settings")
fi
# The key that works on this machine (2.21.0): the path in settings.local.json may be another system's.
# shellcheck disable=SC1091  # aes-machine.sh, next to this script
source "$root/.claude/scripts/aes-machine.sh"
key=$(aes_app_key "$key" || echo "${key/#\~/$HOME}")
if [[ -n "$app_id" ]]; then
  # What the flow needs from the app (2.7.2): contents and pull requests to merge and update, commit
  # statuses so the orchestrator can record the verifier's PASS (aes-verified.sh, aes-todo #74: 403).
  why=$(cd "$root" && bash .claude/scripts/gh-app-token.sh --reaches "$repo" 2>&1 >/dev/null); case $? in
    0) ok "the app is installed on $repo" ;;
    4) bad "$why" ;;
    *) warn "could not check that the app is installed on $repo: $why" ;;
  esac
  perms=$(cd "$root" && bash .claude/scripts/gh-app-token.sh --permissions 2>/dev/null || echo '{}')
  for p in contents pull_requests statuses; do
    v=$(jq -r --arg p "$p" '.[$p] // "none"' <<< "$perms")
    if [[ "$v" == write ]]; then ok "app: $p = write"
    else bad "app: $p = $v. In the app's settings (Permissions → Repository permissions) set $([[ $p == statuses ]] && echo '"Commit statuses"' || echo "\"$p\"") to \"Read and write\", then accept the change in the installation (Settings → Applications → the app → Review request)"; fi
  done
fi
if [[ -z "$app_id" ]]; then
  warn "no app in .claude/settings.local.json (personal mode): approving cannot merge by itself; merge the PRs yourself"
elif [[ "$(gh variable get AES_APP_ID -R "$repo" 2>/dev/null)" == "$app_id" ]] && gh secret list -R "$repo" 2>/dev/null | grep -q '^AES_APP_PRIVATE_KEY'; then
  ok "AES_APP_ID and AES_APP_PRIVATE_KEY already in the repository"
elif [[ ! -f "$key" ]]; then
  bad "the app's key is not at $key: gh secret set AES_APP_PRIVATE_KEY -R $repo < <your .pem>"
else
  answer=y
  if (( ! yes )); then
    printf '        Upload the app'"'"'s private key as the secret AES_APP_PRIVATE_KEY of %s? It lets the CI merge and update PRs as the app (it has no Workflows permission). [y/N] ' "$repo"
    read -r answer
  fi
  if [[ "$answer" =~ ^[yYsS] ]]; then
    run gh variable set AES_APP_ID -R "$repo" --body "$app_id" && run gh secret set AES_APP_PRIVATE_KEY -R "$repo" < "$key" \
      && ok "AES_APP_ID and AES_APP_PRIVATE_KEY set"
  else
    warn "not uploaded: approving will not merge by itself (aes-flow.yml says so on each approval)"
  fi
fi

step "Labels"
run gh label create aes:conflict -R "$repo" --color B60205 --description "The PR conflicts with its target: its orchestrator resolves it" --force >/dev/null \
  && ok "aes:conflict"

step "Technical amendments merge by themselves (--plan, 2.11.0)"
cur=$(gh variable get AES_AUTOMERGE_PLAN -R "$repo" 2>/dev/null || echo 0)
if [[ $plan == off ]]; then
  run gh variable set AES_AUTOMERGE_PLAN -R "$repo" --body 0 && ok "off: every spec/ PR waits for your approval"
elif [[ $plan == on ]]; then
  if run gh api -X PUT "repos/$repo/actions/permissions/workflow" -F can_approve_pull_request_reviews=true --silent 2>/dev/null; then
    ok "GitHub Actions may approve PRs"
  else
    bad "could not let GitHub Actions approve PRs: Settings → Actions → General → \"Allow GitHub Actions to create and approve pull requests\""
  fi
  co=$(git -C "$root" show origin/dev:.github/CODEOWNERS 2>/dev/null || cat "$root/.github/CODEOWNERS" 2>/dev/null)
  if grep -qE '^/specs/\*/plan\.md[[:space:]]*$' <<< "$co"; then ok "CODEOWNERS leaves the technical plan without an owner"
  else
    warn "CODEOWNERS still requires you for the plan. Add at its end (a .github/ change, yours):"
    printf '        /specs/*/plan.md\n        /specs/*/TASK-*.md\n        /specs/*/TASK-*.scope\n'
  fi
  run gh variable set AES_AUTOMERGE_PLAN -R "$repo" --body 1 && ok "AES_AUTOMERGE_PLAN=1: a spec/ PR with only plan.md, TASK-* or .scope merges when CI is green"
else
  [[ $cur == 1 ]] && ok "on (AES_AUTOMERGE_PLAN=1; --no-plan turns it off)" || echo "      off (--plan turns it on)"
fi

step "The integration train (--train, 2.18.0, 07 §10.1)"
cur=$(gh variable get AES_TRAIN -R "$repo" 2>/dev/null || echo 0)
if [[ $train == off ]]; then
  run gh variable set AES_TRAIN -R "$repo" --body 0 && ok "off: an approved PR merges by itself, one by one"
elif [[ $train == on ]]; then
  if run gh api -X PUT "repos/$repo/actions/permissions/workflow" -F can_approve_pull_request_reviews=true --silent 2>/dev/null; then
    ok "GitHub Actions may approve PRs (a train with only automatic resolutions)"
  else
    bad "could not let GitHub Actions approve PRs: Settings → Actions → General → \"Allow GitHub Actions to create and approve pull requests\""
  fi
  run gh label create aes:train -R "$repo" --color 0E8A16 --description "Approved: merges into dev with the next train (AES 07 §10.1)" --force >/dev/null && ok "aes:train"
  run gh variable set AES_TRAIN -R "$repo" --body 1 && ok "AES_TRAIN=1: approved PRs that overlap board, and the flow builds the train when they are ready"
else
  [[ $cur == 1 ]] && ok "on (AES_TRAIN=1; --no-train turns it off)" || echo "      off (--train turns it on)"
fi

step "T0 with no behaviour merges by itself (--t0, 2.20.0, 04 §10)"
cur=$(gh variable get AES_AUTOMERGE_T0 -R "$repo" 2>/dev/null || echo 0)
if [[ $t0 == off ]]; then
  run gh variable set AES_AUTOMERGE_T0 -R "$repo" --body 0 && ok "off: every chore/ PR waits for your approval"
elif [[ $t0 == on ]]; then
  if run gh api -X PUT "repos/$repo/actions/permissions/workflow" -F can_approve_pull_request_reviews=true --silent 2>/dev/null; then
    ok "GitHub Actions may approve PRs"
  else
    bad "could not let GitHub Actions approve PRs: Settings → Actions → General → \"Allow GitHub Actions to create and approve pull requests\""
  fi
  gh label create aes:human -R "$repo" --color FBCA04 --description "The human approves this PR even if the flow could (AES 04 §10)" --force >/dev/null 2>&1 || true
  run gh variable set AES_AUTOMERGE_T0 -R "$repo" --body 1 && ok "AES_AUTOMERGE_T0=1: a chore/ PR with no code, manifest, protected path or migration merges when CI is green (label aes:human keeps one for you)"
else
  [[ $cur == 1 ]] && ok "on (AES_AUTOMERGE_T0=1; --no-t0 turns it off)" || echo "      off (--t0 turns it on; node .claude/scripts/aes-trust.mjs says whether the track record supports it)"
fi
