#!/usr/bin/env bash
# AES — CI context: what kind of branch it is and what must run (standard/05 §12).
#
# The logic lives here and not in the workflow so it can be tested locally. The workflow runs
# the copy from the protected branch (base), like the guard.
#
# Input variables:
#   EVENT        pull_request | push | merge_group (a merge queue: checked like a push to its target)
# Kinds: task, qa, spec, close, release, backmerge, maintenance (chore/<ID>-…: a T0, 04 §10), train
# (train/<stamp>: several approved PRs together, 2.18.0, 07 §10.1), other, push.
# deps_changed / audit_blocks / audit_why (2.4, 2.6.3): the change touches dependency files; the audit
# blocks (then, in a release and on a push to main), and why: deps | release | main.
# docs_only (2.25.0): a PR into dev that changes only documents and an item's plan, which nothing in the product
# reads. CI then skips the build, the tests and the audit: it checks the route, the approvals and the files. The push to dev after the merge runs
# everything.
#   HEAD_BRANCH  the PR's branch (empty on push)
#   TARGET       the PR's target branch (dev | main) or the pushed branch
#   BASE         protected ref to compare with (e.g. origin/dev); on push, HEAD
#
# It prints key=value lines (for $GITHUB_OUTPUT):
#   kind     task | qa | spec | close | release | backmerge | maintenance | train | other | push
#   target   dev | main
#   route_error  empty if the branch → target combination is valid (standard/07 §7–9)
#   item     the item's ID (US-002, BUG-004, ST-001...) or empty
#   task     the task's ID (only kind=task)
#   wanted   Playwright tags of the item in progress, without @, separated by |
#   active   closed items in regression (a file per item in specs/active/ since 2.10.0, and the lines of the
#            older specs/active-stories.txt), in the base, separated by |
#   verify_green  verification commands that must PASS (paths in the base), space-separated
#   verify_red    this branch's new verification commands that must FAIL (paths in the branch)
set -euo pipefail

EVENT="${EVENT:-push}"
HEAD_BRANCH="${HEAD_BRANCH:-}"
BASE="${BASE:-HEAD}"

TARGET="${TARGET:-dev}"; TARGET=${TARGET#refs/heads/}   # a merge queue gives refs/heads/<branch> (2.7)
kind=push; item=""; task=""; route_error=""
if [[ "$EVENT" == "pull_request" ]]; then
  case "$HEAD_BRANCH" in
    task/*/*)     kind=task; item=$(cut -d/ -f2 <<< "$HEAD_BRANCH"); task=$(cut -d/ -f3 <<< "$HEAD_BRANCH") ;;
    # The item is the ID at the start, whatever follows (2.12.1: qa/US-007-fix was read as an item "US-007-fix").
    qa/*)         kind=qa;   item=$(sed -nE 's#^qa/([A-Z]+-[0-9]+).*#\1#p' <<< "$HEAD_BRANCH") ;;
    spec/*-close) kind=close; item=${HEAD_BRANCH#spec/}; item=${item%-close} ;;
    spec/*)       kind=spec; item=$(sed -nE 's#^spec/([A-Z]+-[0-9]+).*#\1#p' <<< "$HEAD_BRANCH") ;;
    dev)          kind=release ;;
    main)         kind=backmerge ;;
    train/*)      kind=train ;;
    chore/*)      kind=maintenance; item=$(sed -nE 's#^chore/([A-Z]+-[0-9]+).*#\1#p' <<< "$HEAD_BRANCH") ;;
    *)            kind=other ;;
  esac
  # Valid routes: only releases (dev → main) and hotfixes (work branches of a BUG-NNN) go to main.
  # Everything else and the back-merges (main → dev) go to dev.
  case "$TARGET" in
    main)
      if [[ "$kind" == "release" ]]; then :
      elif [[ "$kind" == "train" ]]; then route_error="A train (train/…) goes to dev, never to main (07 §10.1)."
      elif [[ "$kind" =~ ^(task|qa|spec|close)$ && "$item" =~ ^BUG-[0-9]+$ ]]; then :
      else route_error="Only releases (a PR from dev) and hotfixes (work branches of a BUG-NNN, standard/07 §9) reach main. This branch ($HEAD_BRANCH) goes to dev."
      fi ;;
    dev)
      if [[ "$kind" == "release" ]]; then route_error="dev cannot be the branch of a PR into dev."
      fi ;;
    *) route_error="Unexpected target $TARGET: PRs go to dev or main." ;;
  esac
fi

clean_list() { sed 's/#.*//' | tr -d ' \r' | { grep -v '^$' || true; }; }

# In a release or a back-merge, the regression is the result's (HEAD = the PR's merge): both
# branches are protected and the list of items travels with them (standard/05 §12).
REG_REF="$BASE"
[[ "$kind" == "release" || "$kind" == "backmerge" || "$kind" == "train" ]] && REG_REF=HEAD

# Closed items (regression).
active=$( { git show "$REG_REF:specs/active-stories.txt" 2>/dev/null || true
            git ls-tree --name-only "$REG_REF" specs/active/ 2>/dev/null | sed 's#^specs/active/##' | grep -vE '^\.|README' || true; } \
          | clean_list | sort -u | paste -sd'|')

# The task's criteria, read from the base (like the surface). With no file: the whole item.
# With "none" (2.1, 04 §3): a single-layer task that only turns technical tests green; acceptance
# runs only the regression.
wanted=""; criteria=""; no_criteria=0
# A Spike (SP-NNN, 2.18.2, 01 §7) delivers no behaviour: no acceptance of its own, at its tasks or its close
# (Akashic_finance SP-001 had to add a .verify only so that its close could pass).
if [[ "$item" == SP-* ]]; then no_criteria=1
elif [[ -n "$item" && ( "$kind" == "task" || "$kind" == "close" ) ]]; then
  wanted="$item"
  if [[ "$kind" == "task" ]]; then
    # An integration group (task/<ID>/TASK-001+TASK-002, 04 §5): the union of the tasks' criteria;
    # "none" only if every task of the group says none.
    raw_criteria=""; nones=0; ntasks=0
    for t in ${task//+/ }; do
      ntasks=$((ntasks + 1))
      part=$( { git show "$BASE:specs/$item/$t.criteria" 2>/dev/null || true; } | clean_list)
      if grep -qix 'none' <<< "$part"; then nones=$((nones + 1)); else raw_criteria+="$part"$'\n'; fi
    done
    raw_criteria=$(sort -u <<< "$raw_criteria" | { grep -v '^$' || true; })
    if (( nones == ntasks )); then no_criteria=1; wanted=""; fi
    criteria=$( { grep -E '^(AC-[0-9]+|BUG-[0-9]+)$' <<< "$raw_criteria" || true; })
    if [[ $no_criteria -eq 0 && -n "$criteria" ]]; then
      # AC-NN → <item>-AC-NN ; BUG-NNN → BUG-NNN (the defect's own tag)
      wanted=$(sed -E "s/^(AC-[0-9]+)$/$item-\1/" <<< "$criteria" | paste -sd'|')
    fi
  fi
fi

# Verification commands (specs/<ID>/*.verify).
list_verify() {  # list_verify <ref> <item>
  git ls-tree -r --name-only "$1" -- "specs/$2/" 2>/dev/null | { grep -E '\.verify$' || true; }
}
verify_green=""; verify_red=""
# Regression: those of every closed item (in tasks, close, main, and since 2.12.0 qa/ too: a qa/ PR that moved a
# test helper left a closed item's .verify red, and only the next task's CI saw it; aes-todo US-027 P1).
if [[ "$kind" != "spec" ]]; then
  while IFS= read -r a; do
    [[ -z "$a" ]] && continue
    verify_green+=" $(list_verify "$REG_REF" "$a" | paste -sd' ')"
  done <<< "$(tr '|' '\n' <<< "$active")"
fi
# The item in progress.
if [[ -n "$item" ]]; then
  case "$kind" in
    task)
      if [[ $no_criteria -eq 1 ]]; then
        :   # technical tests only: the item's verification commands run at its last task and close
      elif [[ -n "$criteria" ]]; then
        while IFS= read -r c; do
          # BUG-NNN.verify; for an acceptance criterion, <ID>-AC-NN.verify or AC-NN.verify.
          for v in "$c" "$item-$c"; do
            git cat-file -e "$BASE:specs/$item/$v.verify" 2>/dev/null && verify_green+=" specs/$item/$v.verify"
          done
        done <<< "$criteria"
        git cat-file -e "$BASE:specs/$item/$item.verify" 2>/dev/null && verify_green+=" specs/$item/$item.verify"
      else
        verify_green+=" $(list_verify "$BASE" "$item" | paste -sd' ')"
      fi
      ;;
    close)
      verify_green+=" $(list_verify "$BASE" "$item" | paste -sd' ')"
      ;;
    qa|spec)
      # RED: only the commands this branch adds or changes.
      verify_red=$(git diff --name-only --diff-filter=AM "$BASE"...HEAD -- "specs/$item/" 2>/dev/null \
        | { grep -E '\.verify$' || true; } | paste -sd' ')
      ;;
  esac
fi
# A train (2.18.0): each car is a merge commit "aes-train: <branch> (#N)" on the first-parent line. Its
# acceptance is the union of what each car's own CI asks (its item's criteria, its verification commands),
# computed by this same script as for that car's PR; plus the regression of the result (REG_REF=HEAD: the
# cars were approved one by one). What each car's CI checks only about itself (RED, guard, budget) already
# ran on its PR.
cars=""
if [[ "$kind" == "train" ]]; then
  while IFS= read -r car; do
    [[ -z "$car" ]] && continue
    cars+="${cars:+ }$car"
    # Read from the result (HEAD): a car's criteria may come with another car of the same train (its qa/).
    out=$(EVENT=pull_request HEAD_BRANCH="$car" TARGET=dev BASE=HEAD bash "$0" 2>/dev/null || true)
    w=$(sed -n 's/^wanted=//p' <<< "$out"); v=$(sed -n 's/^verify_green=//p' <<< "$out")
    [[ -n "$w" ]] && wanted+="${wanted:+|}$w"
    verify_green+=" $v"
  done < <(git log --first-parent --merges --format=%s "$BASE..HEAD" 2>/dev/null | sed -nE 's/^aes-train: ([^ ]+) \(#[0-9]+\)$/\1/p' | tac)
  wanted=$(tr '|' '\n' <<< "$wanted" | { grep -v '^$' || true; } | sort -u | paste -sd'|')
fi
verify_green=$(tr ' ' '\n' <<< "$verify_green" | { grep -v '^$' || true; } | sort -u | paste -sd' ')

# Does the change touch dependency manifests or lockfiles? The dependency audit only blocks then,
# and in a release (2.4): a new advisory in the registry is not caused by an unrelated PR.
DEPS_RE='(^|/)(package\.json|package-lock\.json|pnpm-lock\.yaml|yarn\.lock|requirements[^/]*\.txt|poetry\.lock|pyproject\.toml|uv\.lock|Cargo\.toml|Cargo\.lock|go\.mod|go\.sum|[^/]*\.csproj|packages\.lock\.json|Directory\.Packages\.props|composer\.(json|lock)|Gemfile(\.lock)?)$'
# Since 2.5 the dependency files come from ci/ecosystems.tsv (every package ecosystem AES knows),
# next to this script; the list above is the fallback.
if [[ -f "$(dirname "$0")/ecosystems.tsv" ]]; then
  DEPS_RE=$(awk -F'\t' '!/^#/ && $2 == "pkg" { printf "%s%s", (n++ ? "|" : ""), $3 }' "$(dirname "$0")/ecosystems.tsv")
fi
deps_changed=false
if [[ "$EVENT" == pull_request ]] && git diff --name-only "$BASE"...HEAD 2>/dev/null | grep -E "$DEPS_RE" >/dev/null; then deps_changed=true; fi
# A push to dev does not block on the audit (2.6.3): a new advisory turned dev red on every merge, for
# changes that did not touch dependencies (aes-todo CH-009). It blocks the PR that changes dependencies,
# the release, and main.
audit_blocks=false; audit_why=""
if [[ "$deps_changed" == true ]]; then audit_blocks=true; audit_why=deps
elif [[ "$kind" == release ]]; then audit_blocks=true; audit_why=release
elif [[ "$EVENT" != pull_request && "$TARGET" == main ]]; then audit_blocks=true; audit_why=main; fi

# Only documents? Never a task or a qa/ branch (they have their own proof), and never what leads to main.
docs_only=false
if [[ "$EVENT" == pull_request && "$TARGET" == dev && "$kind" =~ ^(spec|close|maintenance|other)$ ]]; then
  # --no-renames: code moved to a document counts as deleted code.
  changed=$(git diff --no-renames --name-only "$BASE"...HEAD 2>/dev/null || true)
  DOCS_RE='^(docs/.+\.md|specs/[^/]+/[^/]+\.(md|scope|criteria)|specs/active/[^/]+|specs/active-stories\.txt|\.(claude|opencode|agents|codex)/.+\.md|[^/]+\.md)$'
  if [[ -n "$changed" ]] && ! grep -qvE "$DOCS_RE" <<< "$changed"; then
    docs_only=true
    # A document the product or a verification command reads by its path is not only a document.
    read_by=$(git grep -lF -f - HEAD -- ':!*.md' ':!docs' ':!ci' ':!.github' ':!.claude' ':!.opencode' ':!.opencodereview' ':!.agents' ':!.codex' ':!opencode.json' ':!specs/*.scope' ':!specs/*.criteria' <<< "$changed" 2>/dev/null || true)
    if [[ -n "$read_by" ]]; then docs_only=false; fi
  fi
fi

echo "kind=$kind"
echo "target=$TARGET"
echo "route_error=$route_error"
echo "reg_ref=$REG_REF"
echo "item=$item"
echo "task=$task"
scopes=""
[[ -n "$task" ]] && for t in ${task//+/ }; do scopes+="${scopes:+ }specs/$item/$t.scope"; done
echo "scopes=$scopes"
echo "wanted=$wanted"
echo "active=$active"
echo "cars=$cars"
echo "verify_green=$verify_green"
echo "verify_red=$verify_red"
echo "docs_only=$docs_only"
echo "deps_changed=$deps_changed"
echo "audit_blocks=$audit_blocks"
echo "audit_why=$audit_why"
