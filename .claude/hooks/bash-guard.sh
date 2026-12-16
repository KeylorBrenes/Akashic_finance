#!/usr/bin/env bash
# AES — PreToolUse (Bash and PowerShell). Layer L2: friction, not a guarantee.
# The terminal can write files even if Edit/Write are blocked. This hook intercepts
# the obvious cases; the real guarantee is the CI guard (L3).
set -uo pipefail
# shellcheck source=/dev/null
source "$(dirname "$0")/lib.sh"

aes_read_input
AES_ROLE=$(aes_role)
cmd=$(aes_get '.tool_input.command')
[[ -z "$cmd" ]] && exit 0

# Paths this role cannot write (unanchored; combined below).
case "$AES_ROLE" in
  "")                    paths='(src|web|tests)(/|[[:space:]"'\'']|$)' ;;
  qa)                    paths='((src|web|specs|ci|\.github|\.claude|\.opencode|\.opencodereview)(/|[[:space:]"'\'']|$)|opencode\.json|AGENTS\.md|CLAUDE\.md)' ;;
  programmer|mechanic)   paths='((tests/acceptance|specs|ci|\.github|\.claude|\.opencode|\.opencodereview|docs/ci)(/|[[:space:]"'\'']|$)|opencode\.json|AGENTS\.md|CLAUDE\.md)' ;;
  *)                     paths='' ;;
esac

# Only these count as writing:
#  - a redirection TO the path (> path, >> path), not "2>&1" or "> /dev/null";
#  - a write operation whose argument, in the same simple command, is the path.
if [[ -n "$paths" ]]; then
  redirect_re=">{1,2}[[:space:]]*[\"']?(\./)?${paths}"
  ops_re="(\btee\b|\bsed[[:space:]]+-i|\bperl[[:space:]]+-pi|\brm\b|\bmv\b|\bcp\b|\btruncate\b|\btouch\b|\bmkdir\b|Set-Content|Add-Content|Out-File|New-Item|Remove-Item|Move-Item|Copy-Item)[^;&|]*[[:space:]\"'=](\./)?${paths}"
fi

# Git and GitHub: subagents do not publish, switch branches or rewrite history.
# Exception (2.4): the verifier may READ the CI and the PR of what it verifies, so it does not re-run
# what CI already ran on the same commit (aes-todo CH-002, P4). Only these read-only subcommands,
# with nothing that writes.
gh_read_re='^[[:space:]]*(bash[[:space:]]+\.claude/scripts/agent-gh\.sh|gh)[[:space:]]+(run[[:space:]]+(view|list)|pr[[:space:]]+(view|checks|diff))([[:space:]][^;&|`$]*)?$'
gh_write_re='(--method|[[:space:]]-X[[:space:]]|[[:space:]]-[fF][[:space:]]|--field|--raw-field|--web|[[:space:]]--edit)'
verifier_reads_ci=0
if [[ "$AES_ROLE" == verifier && "$cmd" =~ $gh_read_re && ! "$cmd" =~ $gh_write_re ]]; then verifier_reads_ci=1; fi
# Exception (2.9.3): the role that owns a conflicting file resolves it, so it may bring the base into its
# own branch, in its own worktree: `git merge [--no-edit] origin/dev|main` and `git merge --abort`. Only
# that, never another branch; the push stays the orchestrator's (aes-todo #105: QA could not merge, the
# orchestrator could not write the tests, and the conflict had no owner).
merge_base_re='^[[:space:]]*git[[:space:]]+merge([[:space:]]+--no-edit|[[:space:]]+--no-ff)*[[:space:]]+origin/(dev|main)[[:space:]]*$|^[[:space:]]*git[[:space:]]+merge[[:space:]]+--abort[[:space:]]*$'
role_merges_base=0
if [[ "$AES_ROLE" =~ ^(programmer|qa|mechanic)$ && "$cmd" =~ $merge_base_re ]]; then role_merges_base=1; fi
# A push the agents' app cannot make (2.19.2, Akashic_finance US-001): a new branch created before a workflow change
# reached dev differs from dev in .github/workflows, GitHub reads that as a change to the workflows, and an app without the Workflows permission is
# refused at the push. Bring dev in first (aes-sync.sh <branch>), when the branch itself does not touch workflows.
if [[ -z "$AES_ROLE" && "$cmd" =~ (^|[;&|[:space:]])git([[:space:]]+-C[[:space:]]+([^[:space:]]+))?[[:space:]]+push([[:space:]]|$) ]]; then
  pdir=${BASH_REMATCH[3]:-$(aes_get '.cwd')}; pdir=${pdir//\"/}; pdir=${pdir:-.}
  if git -C "$pdir" rev-parse -q --verify origin/dev >/dev/null 2>&1; then
    pmb=$(git -C "$pdir" merge-base origin/dev HEAD 2>/dev/null || true)
    pbr=$(git -C "$pdir" rev-parse --abbrev-ref HEAD 2>/dev/null || true)
    # Only a branch's first push: once it is on origin, GitHub compares a push with the branch's own tip.
    if [[ -n "$pmb" && "$pbr" != dev && "$pbr" != main ]] && ! git -C "$pdir" rev-parse -q --verify "origin/$pbr" >/dev/null 2>&1 \
       && ! git -C "$pdir" diff --quiet "$pmb" origin/dev -- .github/workflows 2>/dev/null \
       && git -C "$pdir" diff --quiet "$pmb" HEAD -- .github/workflows 2>/dev/null; then
      aes_block "the branch '$pbr' predates a workflow change in dev: GitHub sees the push as changing .github/workflows, and the agents' app may not. Bring dev in first: bash .claude/scripts/aes-sync.sh $pbr (then push). Command: $cmd"
    fi
  fi
fi

# The verifier's reads are one command per call (2.18.1, Akashic_finance FL-BUG-001-4: "gh pr checks 24; gh pr view …"
# was refused as "publishing", and the verifier re-ran everything instead of reading CI).
if [[ "$AES_ROLE" == verifier && $verifier_reads_ci -eq 0 && "$cmd" =~ (^|[;&|[:space:]])gh[[:space:]]+(run[[:space:]]+(view|list)|pr[[:space:]]+(view|checks|diff)) && ! "$cmd" =~ $gh_write_re ]]; then
  aes_block "the verifier reads CI with ONE read-only command per call (gh run view|list, gh pr view|checks|diff), without ';', '&&', '|' or '\$(…)'. Split it into separate calls. Command: $cmd"
fi
if [[ -n "$AES_ROLE" && $verifier_reads_ci -eq 0 && $role_merges_base -eq 0 ]]; then
  if [[ "$cmd" =~ (^|[;&|[:space:]])(git[[:space:]]+(push|switch|checkout|reset|rebase|merge|clean|worktree|branch[[:space:]]+-[dDmM])|gh[[:space:]]) || "$cmd" =~ agent-gh\.sh ]]; then
    aes_block "subagents do not publish, switch branches or rewrite history. The orchestrator does that. Command: $cmd"
  fi
  if [[ "$cmd" =~ --no-verify ]]; then
    aes_block "skipping git hooks (--no-verify) is not allowed."
  fi
fi

# The manual test's tools (2.7.2) belong to the verifier and the orchestrator's demo: the programmer and
# QA prove their work with tests, not by poking the running servers. And only the orchestrator records
# the verifier's result (aes/verifier): a role that records its own PASS is no PASS.
if [[ "$AES_ROLE" =~ ^(programmer|qa|mechanic)$ && "$cmd" =~ aes-(servers|probe)\.sh ]]; then
  aes_block "the manual test's servers and probes are the verifier's (and the orchestrator's demo). Prove it with tests. Command: $cmd"
fi
if [[ -n "$AES_ROLE" && ( "$cmd" =~ aes-verified\.sh || "$cmd" =~ aes/verifier || "$cmd" =~ /statuses/ ) ]]; then
  aes_block "only the orchestrator records the verifier's result (aes-verified.sh). Command: $cmd"
fi

# The orchestrator does not enter a worktree (aes-todo FL-016): its shell would stay there, and closing
# the worktree fails ("Permission denied" on Windows). It runs commands inside with aes-wt.sh run or git -C.
cd_wt_re='(^|[;&|({][[:space:]]*)(cd|pushd|Set-Location)[[:space:]]+[^;&|]*\.(claude|aes)[/\\]worktrees'
# A cd whose target is not written out ("$p", $(…), `…`) cannot be checked, so it is refused too (2.12.1:
# aes-todo FL-BUG-012-1, `cd "$p" && …` into a worktree went through).
cd_var_re='(^|[;&|({][[:space:]]*)(cd|pushd|Set-Location)[[:space:]]+["'"'"']?[^;&|"'"'"' ]*[$`]'
if [[ -z "$AES_ROLE" && "$cmd" =~ $cd_var_re ]]; then
  aes_block "the orchestrator does not cd to a path held in a variable (it may be a worktree). Use: bash .claude/scripts/aes-wt.sh run <branch> -- <command>, or git -C <path>. Command: $cmd"
fi
if [[ -z "$AES_ROLE" && "$cmd" =~ $cd_wt_re ]]; then
  aes_block "the orchestrator does not cd into a worktree. Use: bash .claude/scripts/aes-wt.sh run <branch> -- <command>, or git -C <path>. Command: $cmd"
fi

# No role stashes (2.11.0): the stash stack is one for every worktree of the repo, so one role's stash can be
# popped into another role's work (aes-todo FL-BUG-007-1). To set work aside, commit it or keep a patch file.
if [[ "$AES_ROLE" =~ ^(programmer|qa|mechanic)$ && "$cmd" =~ (^|[;&|[:space:]])git[[:space:]]+stash ]]; then
  aes_block "git stash is shared by every worktree: another role could pop yours. Commit the work in progress, or save it with git diff > /tmp/<name>.patch."
fi

# The verifier is read-only: it does not commit or write inside the repo. The auditor too (2.19.0).
if [[ "$AES_ROLE" == "verifier" || "$AES_ROLE" == "auditor" ]]; then
  if [[ "$cmd" =~ (^|[;&|[:space:]])git[[:space:]]+(add|commit|stash|apply|am|cherry-pick) ]]; then
    aes_block "the verifier is read-only (no add/commit/stash)."
  fi
  if [[ "$cmd" =~ (sed[[:space:]]+-i|perl[[:space:]]+-pi|Set-Content|Out-File) ]]; then
    aes_block "the verifier does not modify files."
  fi
fi

if [[ -n "$paths" ]] && [[ "$cmd" =~ $redirect_re || "$cmd" =~ $ops_re ]]; then
  aes_block "the command seems to write to a path this role cannot touch. If it is a read, rephrase it without redirections. Command: $cmd"
fi

# An inline script (node -e, python -c, perl -e, ruby -e, deno eval, pwsh -Command) can write any file the
# hook cannot see (aes-todo CH-009, 2.6.3). One that names a path this role cannot touch is blocked: files
# are written with Edit/Write, which the hooks check, and read with Read or cat.
inline_re='(\bnode(\.exe)?[[:space:]]+(-e|--eval|-p|--print)\b|\bpython3?(\.exe)?[[:space:]]+-c\b|\bperl[[:space:]]+-[A-Za-z]*e\b|\bruby[[:space:]]+-e\b|\bdeno[[:space:]]+eval\b|\b(pwsh|powershell)(\.exe)?[[:space:]]+(-c|-Command)\b)'
if [[ -n "$paths" && "$cmd" =~ $inline_re ]] && [[ "$cmd" =~ [[:space:]\"\'=\(\`,](\./)?${paths} ]]; then
  aes_block "an inline script (node -e, python -c…) that names a path this role cannot touch: the hooks cannot see what it writes. Use Edit/Write to change files, Read or cat to read them. Command: $cmd"
fi
exit 0
