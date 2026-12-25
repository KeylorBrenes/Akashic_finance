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

# The mutations given to aes-mutate.py on stdin are data: their text may contain "git push" or "> crates/". Only
# with a quoted delimiter (nothing in it expands). Its test command does run, so it stays in what is checked, and so
# does whatever follows the delimiter. Mutations that cannot be read are checked whole.
mutate_re=$'(^|[;&|[:space:]])python3?[[:space:]]+\\.claude/scripts/aes-mutate\\.py[[:space:]][^\n]*<<[[:space:]]*[\'"]([A-Za-z_]+)[\'"][^\n]*\n'
if [[ "$cmd" =~ $mutate_re ]]; then
  data=${cmd#*"${BASH_REMATCH[0]}"}; head=${cmd%"$data"}
  rest=$'\n'"$data"$'\n'
  end=$'\n'"${BASH_REMATCH[2]}"$'\n'
  spec=${rest%%"$end"*}
  # As text (2.25.0): "key: value" lines, and "| " continues a value. The same rules as aes-mutate.py's read_text.
  if [[ "$rest" == *"$end"* ]] && ! grep -qvE '^((test|mutation|file|old|new|runs|timeout|touch|env):( .*)?|\|( .*)?|[[:space:]]*)$' <<< "$spec"; then
    cmd=$head$(sed -nE 's/^(test|env): //p' <<< "$spec")$'\n'${rest#*"$end"}
  elif [[ "$rest" == *"$end"* ]] && runs=$(jq -er '[(.env // {} | to_entries[] | "\(.key)=\(.value)"), .test[]] | join(" ")' <<< "$spec" 2>/dev/null); then
    cmd=$head$runs$'\n'${rest#*"$end"}
  fi
fi

# One line per command: a continued line is joined and a line break ends a command, like ";". Before, a rule read the
# lines together: "rm <a leftover>" with "bash ci/…" on the next line was refused as a write in ci/ (Akashic_finance
# FL-US-003-3), and "git push" after a "gh pr view" went through.
cmd=${cmd//$'\r'/}; cmd=${cmd//$'\\\n'/ }
cmd="${cmd#"${cmd%%[![:space:]]*}"}"; cmd="${cmd%"${cmd##*[![:space:]]}"}"
cmd=${cmd//$'\n'/;}

# What this role cannot write: folders and files at the repository's root. `subject` is the command with the
# repository's own absolute paths made relative.
cwd=$(aes_get '.cwd'); cwd=${cwd:-$PWD}
top=$(git -C "$cwd" rev-parse --show-toplevel 2>/dev/null || true)
main=$(git -C "$cwd" rev-parse --path-format=absolute --git-common-dir 2>/dev/null || true); main=${main%/.git}
re_escape() { sed 's/[][\\.*^$+?(){}|#]/\\&/g'; }
main_re=$(re_escape <<< "${main:-/nonexistent}"); top_re=$(re_escape <<< "${top:-/nonexistent}")
here="$main_re/\\.aes/worktrees/[^/[:space:]\"';&|]+|$top_re|$main_re"
subject=$(sed -E "s#($here)/##g" <<< "$cmd")
files=''
case "$AES_ROLE" in
  "")                    dirs='src|web|tests' ;;
  qa)                    dirs='src|web|specs|ci|\.github|\.claude|\.opencode|\.opencodereview'; files='opencode\.json|AGENTS\.md|CLAUDE\.md'
                         # Its own files in specs/, the ones role-guard.sh lets it edit.
                         subject=$(sed -E "s#specs/[^/[:space:]\"']+/(acceptance-test-plan\.md|[^/[:space:]\"']+\.verify)#QA-FILE#g" <<< "$subject") ;;
  programmer|mechanic)   dirs='tests/acceptance|specs|ci|\.github|\.claude|\.opencode|\.opencodereview|docs/ci'; files='opencode\.json|AGENTS\.md|CLAUDE\.md' ;;
  verifier|auditor)      # Everything versioned. After a cd out of the repository, only an absolute path is the repository's.
                         dirs=$(git -C "$cwd" ls-tree --name-only HEAD 2>/dev/null | re_escape | paste -sd'|')
                         away=$(sed -E "s#(cd|pushd)[[:space:]]+[\"']?($here)([\"'/[:space:];&|]|\$)#;#g" <<< "$cmd")
                         away_re='(^|[;&|({[:space:]])(cd|pushd)[[:space:]]+["'\'']?(/|~|\$|\.\.)'
                         if [[ "$away" =~ $away_re ]]; then
                           dirs="AES-REPO/($dirs)"; subject=$(sed -E "s#($here)/#AES-REPO/#g" <<< "$cmd")
                         fi ;;
  *)                     dirs='' ;;
esac

# Only these count as writing:
#  - a redirection TO the path (> path, >> path), not "2>&1" or "> /dev/null";
#  - a write operation whose argument, in the same simple command, is the path. A copy writes its last argument
#    (or -t's); the others are read.
paths=''
if [[ -n "$dirs" ]]; then
  paths="(($dirs)(/|[[:space:]\"']|\$)${files:+|$files})"
  start='(^|[;&|({/[:space:]])'
  arg='([^;&|]*[[:space:]"'\''=])?(\./)?'
  redirect_re=">{1,2}[[:space:]]*[\"']?(\./)?${paths}"
  ops_re="(${start}(tee|sed[[:space:]]+-i|perl[[:space:]]+-pi|rm|mv|truncate|touch|mkdir)|Set-Content|Add-Content|Out-File|New-Item|Remove-Item|Move-Item|Copy-Item)([[:space:]]|[^[:alnum:]_[:space:]])${arg}${paths}"
  copy_re="${start}cp[[:space:]]${arg}((($dirs)(/[^[:space:];&|]*)?${files:+|$files})[\"']?[[:space:]]*(\$|[;&|<>)]|[0-9]>)|(-t|--target-directory)[[:space:]=]*(\./)?${paths})"
fi
# The part of the command that writes where this role may not, or nothing.
protected_write() {
  local re rest
  [[ -n "$paths" ]] || return 1
  for re in "$redirect_re" "$ops_re" "$copy_re"; do
    if [[ "$subject" =~ $re ]]; then
      rest=${subject#*"${BASH_REMATCH[0]}"} # the pattern stops at the folder: show the whole path
      rest=${BASH_REMATCH[0]}${rest%%[[:space:];&|]*}
      printf '%s' "${rest//AES-REPO\//}"; return 0
    fi
  done
  return 1
}

# Git and GitHub: subagents do not publish, switch branches or rewrite history.
# Exception (2.4): the verifier may READ the CI and the PR of what it verifies, so it does not re-run
# what CI already ran on the same commit (aes-todo CH-002, P4). Only these read-only subcommands,
# with nothing that writes.
gh_read_re='^[[:space:]]*(bash[[:space:]]+\.claude/scripts/agent-gh\.sh|gh)[[:space:]]+(run[[:space:]]+(view|list)|pr[[:space:]]+(view|checks|diff))([[:space:]][^;&|`$<>]*)?'
# Its output may be shortened (2>&1, | head, tail, grep, cut, wc, jq: none of them writes): 9 of the 57
# refusals in Akashic_finance's sessions were that.
gh_read_re+='([[:space:]]2>(&1|[[:space:]]*/dev/null))?([[:space:]]*\|[[:space:]]*(head|tail|grep|cut|wc|jq)([[:space:]]([^;&|`$<>"'"'"']|"[^"`$]*"|'"'"'[^'"'"']*'"'"')*)?)*'
gh_read_re+='([[:space:]]*>{1,2}[[:space:]]*[^;&|`$<>[:space:]]+([[:space:]]+2>&1)?)?[[:space:]]*$' # saved: where, checked below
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
      aes_block "the branch '$pbr' predates a workflow change in dev: GitHub sees the push as changing .github/workflows, and the agents' app may not." \
        "bring dev in first: bash .claude/scripts/aes-sync.sh $pbr (then push)."
    fi
  fi
fi

# It waits for every check, aes/verifier included, which only the verifier's report ends (2.25.0: a verifier hung on it).
watch_re='(^|[;&|[:space:]])gh[[:space:]]+pr[[:space:]]+checks[^;&|]*[[:space:]]--watch'
if [[ "$cmd" =~ $watch_re ]]; then
  aes_block "gh pr checks --watch never ends on a task's PR: it also waits for aes/verifier." \
    "bash .claude/scripts/aes-ci.sh <PR number> (it waits for the rest)." "${BASH_REMATCH[0]}"
fi

# The verifier's reads are one command per call (2.18.1, Akashic_finance FL-BUG-001-4: "gh pr checks 24; gh pr view …"
# was refused as "publishing", and the verifier re-ran everything instead of reading CI).
if [[ "$AES_ROLE" == verifier && $verifier_reads_ci -eq 0 && "$cmd" =~ (^|[;&|[:space:]])gh[[:space:]]+(run[[:space:]]+(view|list)|pr[[:space:]]+(view|checks|diff)) && ! "$cmd" =~ $gh_write_re ]]; then
  aes_block "the verifier reads CI with ONE read-only command per call." \
    "one call per read (gh run view|list, gh pr view|checks|diff) and nothing else in it: no other line, ';', '&&' or '\$(…)'. Only '2>&1' and '| head, tail, grep, cut, wc, jq' may follow." "$cmd"
fi
if [[ -n "$AES_ROLE" && $verifier_reads_ci -eq 0 && $role_merges_base -eq 0 ]]; then
  publish_re='(^|[;&|[:space:]])(git[[:space:]]+(push|switch|checkout|reset|rebase|merge|clean|worktree|branch[[:space:]]+-[dDmM])|gh[[:space:]])[^;&|]*'
  agent_gh_re='[^;&|]*agent-gh\.sh[^;&|]*'
  if [[ "$cmd" =~ $publish_re || "$cmd" =~ $agent_gh_re ]]; then
    aes_block "subagents do not publish, switch branches or rewrite history." \
      "leave that part out and run the rest. If your work needs it, say so in your report: the orchestrator does it. To undo your own uncommitted edit, git restore <file>; to remove a file a tool left, rm <path>." "${BASH_REMATCH[0]}"
  fi
  if [[ "$cmd" =~ --no-verify ]]; then
    aes_block "skipping git hooks (--no-verify) is not allowed." "commit without it and fix what the hook reports."
  fi
fi

# The manual test's tools (2.7.2) belong to the verifier and the orchestrator's demo: the programmer and
# QA prove their work with tests, not by poking the running servers. And only the orchestrator records
# the verifier's result (aes/verifier): a role that records its own PASS is no PASS.
if [[ "$AES_ROLE" =~ ^(programmer|qa|mechanic)$ && "$cmd" =~ aes-(servers|probe)\.sh ]]; then
  aes_block "the manual test's servers and probes are the verifier's (and the orchestrator's demo)." "prove it with tests." "${BASH_REMATCH[0]}"
fi
if [[ -n "$AES_ROLE" && ( "$cmd" =~ aes-verified\.sh || "$cmd" =~ aes/verifier || "$cmd" =~ /statuses/ ) ]]; then
  aes_block "only the orchestrator records the verifier's result (aes-verified.sh)." "give the result in your report."
fi

# The author of the code does not clear the review of it (2.25.0).
if [[ "$AES_ROLE" =~ ^(programmer|qa|mechanic)$ && "$cmd" =~ aes-ocr\.sh[[:space:]]+refute ]]; then
  aes_block "only the verifier refutes a finding of the second review." "give your reason and the lines that prove it in your report." "${BASH_REMATCH[0]}"
fi

# The orchestrator does not enter a worktree (aes-todo FL-016): its shell would stay there, and closing
# the worktree fails ("Permission denied" on Windows). It runs commands inside with aes-wt.sh run or git -C.
cd_wt_re='(^|[;&|({][[:space:]]*)(cd|pushd|Set-Location)[[:space:]]+[^;&|]*\.(claude|aes)[/\\]worktrees'
# A cd whose target is not written out ("$p", $(…), `…`) cannot be checked, so it is refused too (2.12.1:
# aes-todo FL-BUG-012-1, `cd "$p" && …` into a worktree went through).
cd_var_re='(^|[;&|({][[:space:]]*)(cd|pushd|Set-Location)[[:space:]]+["'"'"']?[^;&|"'"'"' ]*[$`]'
if [[ -z "$AES_ROLE" && "$cmd" =~ $cd_var_re ]]; then
  aes_block "the orchestrator does not cd to a path held in a variable (it may be a worktree)." \
    "write the path out if it is not a worktree; for a worktree, bash .claude/scripts/aes-wt.sh run <branch> -- <command>, or git -C <path>." "${BASH_REMATCH[0]}"
fi
if [[ -z "$AES_ROLE" && "$cmd" =~ $cd_wt_re ]]; then
  aes_block "the orchestrator does not cd into a worktree." "bash .claude/scripts/aes-wt.sh run <branch> -- <command>, or git -C <path>." "${BASH_REMATCH[0]}"
fi

# No role stashes (2.11.0): the stash stack is one for every worktree of the repo, so one role's stash can be
# popped into another role's work (aes-todo FL-BUG-007-1). To set work aside, commit it or keep a patch file.
if [[ "$AES_ROLE" =~ ^(programmer|qa|mechanic)$ && "$cmd" =~ (^|[;&|[:space:]])git[[:space:]]+stash ]]; then
  aes_block "git stash is shared by every worktree: another role could pop yours." "commit the work in progress, or save it with git diff > /tmp/<name>.patch."
fi

# The verifier is read-only: it does not commit or write inside the repo. The auditor too (2.19.0). A copy outside
# the repository is theirs to change (05 §3.1 asks the verifier for mutations): before, any "sed -i" was refused,
# also there, while "rm" on the repository's own files went through (Akashic_finance FL-US-003-2).
if [[ "$AES_ROLE" == "verifier" || "$AES_ROLE" == "auditor" ]]; then
  if [[ "$cmd" =~ (^|[;&|[:space:]])git[[:space:]]+(add|commit|stash|apply|am|cherry-pick) ]]; then
    aes_block "the $AES_ROLE is read-only (no add, commit, stash or apply)." "describe the change as a finding in your report. To test a mutation: python3 .claude/scripts/aes-mutate.py." "${BASH_REMATCH[0]}"
  fi
  if part=$(protected_write); then
    aes_block "the $AES_ROLE does not modify the repository's files." \
      "to test a mutation, python3 .claude/scripts/aes-mutate.py (it works on a disposable copy); to keep an output, write it outside the repository. A defect is a finding in your report, not a fix." "$part"
  fi
elif part=$(protected_write); then
  if [[ -z "$AES_ROLE" ]]; then way="delegate the change to the role that owns it (programmer, mechanic or qa)."
  else way="if you only wanted to read it, take the redirection or the writing command (rm, mv, sed -i, tee, touch…) out of the call that names it. If your work needs that file changed, end with BLOCKED and quote this message."; fi
  aes_block "the command writes to a path this role cannot touch." "$way" "$part"
fi

# An inline script (node -e, python -c, perl -e, ruby -e, deno eval, pwsh -Command) can write any file the
# hook cannot see (aes-todo CH-009, 2.6.3). One that names a path this role cannot touch is blocked: files
# are written with Edit/Write, which the hooks check, and read with Read or cat.
inline_re='(\bnode(\.exe)?[[:space:]]+(-e|--eval|-p|--print)\b|\bpython3?(\.exe)?[[:space:]]+-c\b|\bperl[[:space:]]+-[A-Za-z]*e\b|\bruby[[:space:]]+-e\b|\bdeno[[:space:]]+eval\b|\b(pwsh|powershell)(\.exe)?[[:space:]]+(-c|-Command)\b)'
if [[ -n "$paths" && ! "$AES_ROLE" =~ ^(verifier|auditor)$ && "$subject" =~ $inline_re ]] && [[ "$subject" =~ [[:space:]\"\'=\(\`,](\./)?${paths} ]]; then
  aes_block "an inline script (node -e, python -c…) in a command that names a path this role cannot touch: the hooks cannot see what it writes." \
    "Edit or Write to change your files, Read or cat to read the others. If the script does not touch that path, run it in a call of its own." "${BASH_REMATCH[0]}"
fi
exit 0
