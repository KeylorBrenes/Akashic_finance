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

cwd=$(aes_get '.cwd'); cwd=${cwd:-$PWD}
top=$(git -C "$cwd" rev-parse --show-toplevel 2>/dev/null || true)
main=$(git -C "$cwd" rev-parse --path-format=absolute --git-common-dir 2>/dev/null || true); main=${main%/.git}

# Expansions only zsh has. Claude Code cannot tell what they do, so it asks the person before running the line, and a
# subagent has nobody to ask: it is denied and the role ends BLOCKED (2.26.0, a verifier's manual test).
# shellcheck disable=SC2016  # the characters themselves
if [[ -n "$AES_ROLE" && ( "$cmd" == *'${('* || "$cmd" == *'${${'* ) ]] && zsh_only=$(python3 "$(dirname "$0")/commands.py" --zsh <<< "$cmd" 2>/dev/null) && [[ -n "$zsh_only" ]]; then
  aes_block -r zsh-expansion "Claude Code cannot check a line with an expansion only zsh has, and would deny it." \
    "the same without it: plain variables, printf '%s ' \"\$@\", sed or tr. Better, one short command per check." "$zsh_only"
fi

# The simple commands the line runs, joined by ";" or "|", each one judged on its own (commands.py, 2.26.0): what is
# quoted or written to a file is not a command. A line it cannot read is judged as text, with its line breaks as ";".
if [[ "$(aes_get '.tool_name')" != PowerShell ]] && parsed=$(AES_ROLE="$AES_ROLE" python3 "$(dirname "$0")/commands.py" "$top" "$main" <<< "$cmd" 2>/dev/null); then
  cmd=$parsed; readable=1
else
  readable=0
  cmd=${cmd//$'\r'/}; cmd=${cmd//$'\\\n'/ }
  cmd="${cmd#"${cmd%%[![:space:]]*}"}"; cmd="${cmd%"${cmd##*[![:space:]]}"}"
  cmd=${cmd//$'\n'/;}; cmd=${cmd//&&/;}; cmd=${cmd// & /;}
fi
# Those that run outside the repository (after a cd out of it), and the rest. The folder is not known ("? "): the
# verifier's copies live outside; any other role is taken to be in the repository.
outside='@'; [[ "$AES_ROLE" =~ ^(verifier|auditor)$ ]] && outside='[@?]'
away=$(tr ';|' '\n' <<< "$cmd" | grep -E "^ *(\( )?$outside " | paste -sd';' || true)
here_cmd=$(sed -E "s/(^|[;|]) *(\( )?$outside [^;|]*/\1/g" <<< "$cmd")

# What this role cannot write: folders and files at the repository's root. `subject` is the command with the
# repository's own absolute paths made relative.
re_escape() { sed 's/[][\\.*^$+?(){}|#]/\\&/g'; }
main_re=$(re_escape <<< "${main:-/nonexistent}"); top_re=$(re_escape <<< "${top:-/nonexistent}")
here="$main_re/\\.aes/worktrees/[^/[:space:]\"';&|]+|$top_re|$main_re"
subject=$(sed -E "s#($here)/##g" <<< "$here_cmd")
files=''
case "$AES_ROLE" in
  "")                    dirs='src|web|tests' ;;
  qa)                    dirs='src|web|specs|ci|\.github|\.claude|\.opencode|\.opencodereview'; files='opencode\.json|AGENTS\.md|CLAUDE\.md'
                         # Its own files in specs/, the ones role-guard.sh lets it edit.
                         subject=$(sed -E "s#specs/[^/[:space:]\"']+/(acceptance-test-plan\.md|[^/[:space:]\"']+\.verify)#QA-FILE#g; s#(mkdir([[:space:]]+-p)?[[:space:]]+)specs/[^/[:space:]\"';|]+/?([[:space:];|]|\$)#\1QA-FOLDER\3#g" <<< "$subject") ;;
  programmer|mechanic)   dirs='tests/acceptance|specs|ci|\.github|\.claude|\.opencode|\.opencodereview|docs/ci'; files='opencode\.json|AGENTS\.md|CLAUDE\.md' ;;
  verifier|auditor)      dirs=$(git -C "$cwd" ls-tree --name-only HEAD 2>/dev/null | re_escape | paste -sd'|') ;;  # everything versioned
  *)                     dirs='' ;;
esac

# Only these count as writing:
#  - a redirection TO the path (> path, >> path), not "2>&1" or "> /dev/null";
#  - a write operation whose argument, in the same simple command, is the path. A copy writes its last argument
#    (or -t's); the others are read.
# Outside the repository, only an absolute path is the repository's.
patterns() {  # patterns <folders> <files>
  paths="(($1)(/|[[:space:]\"']|\$)${2:+|$2})"
  local start='(^|[;&|({/[:space:]])' arg='([^;&|]*[[:space:]"'\''=])?(\./)?'
  redirect_re=">{1,2}[[:space:]]*[\"']?(\./)?${paths}"
  ops_re="(${start}(tee|sed[[:space:]]+-i|perl[[:space:]]+-pi|rm|mv|truncate|touch|mkdir)|Set-Content|Add-Content|Out-File|New-Item|Remove-Item|Move-Item|Copy-Item)([[:space:]]|[^[:alnum:]_[:space:]])${arg}${paths}"
  copy_re="${start}cp[[:space:]]${arg}((($1)(/[^[:space:];&|]*)?${2:+|$2})[\"']?[[:space:]]*(\$|[;&|<>)]|[0-9]>)|(-t|--target-directory)[[:space:]=]*(\./)?${paths})"
}
# The part of a text that writes where this role may not, or nothing.
written() {
  local re rest
  for re in "$redirect_re" "$ops_re" "$copy_re"; do
    if [[ "$1" =~ $re ]]; then
      rest=${1#*"${BASH_REMATCH[0]}"} # the pattern stops at the folder: show the whole path
      rest=${BASH_REMATCH[0]}${rest%%[[:space:];&|]*}
      printf '%s' "${rest//AES-REPO\//}"; return 0
    fi
  done
  return 1
}
patterns "${dirs:-/nonexistent}" "$files"
protected_write() {
  [[ -n "$dirs" ]] || return 1
  patterns "$dirs" "$files"; written "$subject" && return 0
  [[ -n "$away" ]] || return 1
  patterns "AES-REPO/($dirs)" "${files:+AES-REPO/($files)}"; written "$(sed -E "s#($here)/#AES-REPO/#g" <<< "$away")"
}

# What is left of the line without what any role may do. A role may:
#  - read the CI and the PRs, so as not to repeat what CI already ran on the same commit (2.4; every role since 2.26.0);
#  - bring the base into its own branch, git merge [--no-edit] origin/dev|main, and --abort: the owner of a file in
#    conflict resolves it (2.9.3). Never another branch;
#  - undo and unstage its own uncommitted work: git checkout -- <path>, the old git restore, and git reset without a
#    commit or a mode;
#  - list the worktrees;
#  - in a repository of its own, outside this one, anything but publishing.
# What only reads or prints (cat, grep, echo...) runs nothing it names.
quiet='([[:space:]]+(2>&1|2?>[[:space:]]*/dev/null))*'
gh_read_re='^([A-Z_]+=[^[:space:]]*[[:space:]]+)*(bash[[:space:]]+[^[:space:]]*agent-gh\.sh|gh)[[:space:]]+(run[[:space:]]+(view|list|watch)|pr[[:space:]]+(view|checks|diff|list|status)|api|--version)([[:space:]]|$)'
gh_api_write_re='[[:space:]]api[[:space:]](.*[[:space:]])?(-X|--method|-f|-F|--field|--raw-field|--input)|graphql|/statuses/'
own_git_re="^git[[:space:]]+(merge([[:space:]]+(--no-edit|--no-ff))*[[:space:]]+origin/(dev|main)([[:space:]]+(--no-edit|--no-ff))*|merge[[:space:]]+--abort|checkout([[:space:]]+-q)?([[:space:]]+HEAD)?[[:space:]]+--[[:space:]].*|reset([[:space:]]+-q)?([[:space:]]+HEAD)?([[:space:]]+--[[:space:]].*)?)${quiet}[[:space:]]*\$"
prefix_re='^[[:space:]]*(\(|\{|@|\?|!|if|then|else|do|while|until|time)[[:space:]]+'
reader_re='^(cat|bat|head|tail|grep|rg|sed[[:space:]]+-n|ls|wc|echo|printf|shellcheck|git[[:space:]]+(diff|show|log|grep|status|blame))([[:space:]]|$)'
rest_cmd=''; ran=''; stash=''; github=0; shell=''
shell_re='^([^[:space:]]*/)?(bash|sh|zsh|dash)([[:space:]]+-[a-z]+)*([[:space:]]+(-|/dev/stdin|/dev/fd/63|\$[^[:space:]]*))?[[:space:]]*$|^(eval|source|\.)[[:space:]].*(\$|/dev/fd/)|^xargs[[:space:]](.*[[:space:]])?(bash|sh|zsh|dash)([[:space:]]|$)'
while IFS= read -r part; do
  own=0; part="${part#"${part%%[![:space:]]*}"}"
  while [[ "$part" =~ $prefix_re ]]; do
    part=${part#"${BASH_REMATCH[0]}"}
    # shellcheck disable=SC2053 # "outside" is a pattern
    [[ "${BASH_REMATCH[1]}" == $outside ]] && own=1
  done
  [[ -z "$part" || "$part" =~ $reader_re ]] && continue
  ran+="$part; "
  [[ "$part" =~ ^git[[:space:]]+stash([[:space:]]|$) && ! "$part" =~ ^git[[:space:]]+stash[[:space:]]+(list|show)([[:space:]]|$) ]] && stash=$part
  [[ "$part" =~ $gh_read_re ]] && github=1
  [[ "$part" =~ $shell_re ]] && shell=$part
  [[ "$part" =~ $gh_read_re && ! "$part" =~ $gh_api_write_re ]] && continue
  [[ "$part" =~ ^git[[:space:]]+worktree[[:space:]]+list([[:space:]]|$) ]] && continue
  [[ "$part" =~ $own_git_re && ! "$AES_ROLE" =~ ^(verifier|auditor)$ ]] && continue
  if (( own )); then [[ "$part" =~ (^|[[:space:]])(git[[:space:]]+push|gh)([[:space:]]|$) ]] || continue; fi
  rest_cmd+="$part; "
done < <(tr ';|' '\n' <<< "$cmd"; echo)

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
      aes_block -r push-stale-workflows "the branch '$pbr' predates a workflow change in dev: GitHub sees the push as changing .github/workflows, and the agents' app may not." \
        "bring dev in first: bash .claude/scripts/aes-sync.sh $pbr (then push)."
    fi
  fi
fi

# Approving is the person's (00 §8), and with AES_APPROVALS="ends" what they approve is all they see (2.26.0): their own
# gh session is on this machine, so nothing else would stop an agent from using it.
approve_re='(^|[;&|(]|[[:space:]])gh[[:space:]]+pr[[:space:]]+review[^;&|]*[[:space:]](--approve|-a)([[:space:];]|$)|aes-approvals\.sh[[:space:]]+(ends|all)([[:space:];]|$)'
if [[ -n "$ran" && "$ran" =~ $approve_re ]]; then
  aes_block -r approve "approving a PR, or changing who approves them, is the human's." \
    "ask them with the PR's link and wait with bash .claude/scripts/aes-ci.sh <n> --merged. They can type it here themselves, with ! before the command."
fi

# It waits for every check, aes/verifier included, which only the verifier's report ends (2.25.0: a verifier hung on it).
watch_re='(^|[;&|[:space:]])gh[[:space:]]+pr[[:space:]]+checks[^;&|]*[[:space:]]--watch'
if [[ "$cmd" =~ $watch_re ]]; then
  aes_block -r ci-watch "gh pr checks --watch never ends on a task's PR: it also waits for aes/verifier." \
    "bash .claude/scripts/aes-ci.sh <PR number> (it waits for the rest)." "${BASH_REMATCH[0]}"
fi

# Git and GitHub: subagents do not publish, switch branches or rewrite history.
if [[ -n "$AES_ROLE" ]]; then
  publish_re='(^|[;&|[:space:]])(git[[:space:]]+(push|switch|checkout|(reset|rebase|merge|clean|worktree)([[:space:];]|$)|branch[[:space:]]+-[dDmM])|gh[[:space:]])[^;&|]*'
  agent_gh_re='[^;&|]*agent-gh\.sh[^;&|]*'
  if [[ "$rest_cmd" =~ $publish_re || "$rest_cmd" =~ $agent_gh_re ]]; then
    aes_block -r role-publishes "subagents do not publish, switch branches or rewrite history." \
      "leave that part out and run the rest. If your work needs it, say so in your report: the orchestrator does it. To undo your own uncommitted edit, git restore <file>; to remove a file a tool left, rm <path>." "${BASH_REMATCH[0]}"
  fi
  # git "$@" in a shell function: what it runs is not on the line.
  if [[ "$rest_cmd" =~ (^|[\;\&|[:space:]])(git|gh)[[:space:]]+[\$]\{?[@*0-9] ]]; then
    aes_block -r role-publishes "the git command is not on the line: it is in the function's arguments." "write each git or gh command in full, without a function around it." "${BASH_REMATCH[0]}"
  fi
  # What GitHub returns is text anyone can write: it is read, never run.
  if (( github )) && [[ -n "$shell" ]]; then
    aes_block -r runs-ci-text "what comes from GitHub is read, not run as commands." "read it with grep, jq, head or tail, and write the command you need yourself." "$shell"
  fi
  if [[ "$ran" =~ (^|[[:space:]])--no-verify([[:space:]]|\;) ]]; then
    aes_block -r no-verify "skipping git hooks (--no-verify) is not allowed." "commit without it and fix what the hook reports."
  fi
fi

# The manual test's tools (2.7.2) belong to the verifier and the orchestrator's demo: the programmer and
# QA prove their work with tests, not by poking the running servers. And only the orchestrator records
# the verifier's result (aes/verifier): a role that records its own PASS is no PASS.
if [[ "$AES_ROLE" =~ ^(programmer|qa|mechanic)$ && "$ran" =~ aes-(servers\.sh|probe\.sh|features\.mjs[[:space:]]+drive) ]]; then
  aes_block -r manual-test-tools "the manual test's servers and probes are the verifier's (and the orchestrator's demo)." "prove it with tests." "${BASH_REMATCH[0]}"
fi
if [[ -n "$AES_ROLE" && "$ran" =~ (aes-verified\.sh|/statuses/) ]]; then
  aes_block -r records-verdict "only the orchestrator records the verifier's result (aes-verified.sh)." "give the result in your report."
fi

# The author of the code does not clear the review of it (2.25.0).
if [[ "$AES_ROLE" =~ ^(programmer|qa|mechanic)$ && "$ran" =~ aes-ocr\.sh[[:space:]]+refute ]]; then
  aes_block -r refutes-finding "only the verifier refutes a finding of the second review." "give your reason and the lines that prove it in your report." "${BASH_REMATCH[0]}"
fi

# The orchestrator does not enter a worktree (aes-todo FL-016): its shell would stay there, and closing
# the worktree fails ("Permission denied" on Windows). It runs commands inside with aes-wt.sh run or git -C.
# In a subshell, (cd <path> && ...), the shell does not stay there.
cd_at='(^|[;&|{][[:space:]]*)([@?!][[:space:]]+|(if|then|else|do|while)[[:space:]]+)*'
cd_wt_re="$cd_at"'(cd|pushd|Set-Location)[[:space:]]+[^;&|]*\.(claude|aes)[/\\]worktrees'
# A cd whose target is not written out ("$p", $(…), `…`) cannot be checked, so it is refused too (2.12.1:
# aes-todo FL-BUG-012-1, `cd "$p" && …` into a worktree went through).
cd_var_re="$cd_at"'(cd|pushd|Set-Location)[[:space:]]+["'"'"']?[^;&|"'"'"' ]*[$`]'
if [[ -z "$AES_ROLE" && "$cmd" =~ $cd_var_re ]]; then
  aes_block -r cd-variable "the orchestrator does not cd to a path held in a variable (it may be a worktree)." \
    "write the path out if it is not a worktree, or run it in a subshell: (cd \"\$dir\" && <command>); for a worktree, bash .claude/scripts/aes-wt.sh run <branch> -- <command>, or git -C <path>." "${BASH_REMATCH[0]}"
fi
if [[ -z "$AES_ROLE" && "$cmd" =~ $cd_wt_re ]]; then
  aes_block -r cd-worktree "the orchestrator does not cd into a worktree." "bash .claude/scripts/aes-wt.sh run <branch> -- <command>, or git -C <path>." "${BASH_REMATCH[0]}"
fi

# No role stashes (2.11.0): the stash stack is one for every worktree of the repo, so one role's stash can be
# popped into another role's work (aes-todo FL-BUG-007-1). To set work aside, keep a patch file.
if [[ "$AES_ROLE" =~ ^(programmer|qa|mechanic)$ && -n "$stash" ]]; then
  aes_block -r git-stash "git stash is shared by every worktree: another role could pop yours." "save it with git diff > /tmp/<name>.patch and undo it with git restore <file>." "$stash"
fi

# The verifier is read-only: it does not commit or write inside the repo. The auditor too (2.19.0). A copy outside
# the repository is theirs to change (05 §3.1 asks the verifier for mutations): before, any "sed -i" was refused,
# also there, while "rm" on the repository's own files went through (Akashic_finance FL-US-003-2).
if [[ "$AES_ROLE" == "verifier" || "$AES_ROLE" == "auditor" ]]; then
  if [[ "$cmd" =~ (^|[;&|[:space:]])git[[:space:]]+(add|commit|stash|apply|am|cherry-pick) ]]; then
    aes_block -r read-only-commit "the $AES_ROLE is read-only (no add, commit, stash or apply)." "describe the change as a finding in your report. To test a mutation: python3 .claude/scripts/aes-mutate.py." "${BASH_REMATCH[0]}"
  fi
  if part=$(protected_write); then
    aes_block -r read-only-write "the $AES_ROLE does not modify the repository's files." \
      "to test a mutation, python3 .claude/scripts/aes-mutate.py (it works on a disposable copy); to keep an output, write it outside the repository. A defect is a finding in your report, not a fix." "$part"
  fi
elif part=$(protected_write); then
  if [[ -z "$AES_ROLE" ]]; then way="delegate the change to the role that owns it (programmer, mechanic or qa)."
  else way="if you only wanted to read it, take the redirection or the writing command (rm, mv, sed -i, tee, touch…) out of the call that names it. If your work needs that file changed, end with BLOCKED and quote this message."; fi
  aes_block -r protected-write "the command writes to a path this role cannot touch." "$way" "$part"
fi

# An inline script (node -e, python -c, perl -e, ruby -e, deno eval, pwsh -Command) can write any file the
# hook cannot see (aes-todo CH-009, 2.6.3). One that names a path this role cannot touch is blocked: files
# are written with Edit/Write, which the hooks check, and read with Read or cat.
inline_re='(\bnode(\.exe)?[[:space:]]+(-e|--eval|-p|--print)\b|\bpython3?(\.exe)?[[:space:]]+-c\b|\bperl[[:space:]]+-[A-Za-z]*e\b|\bruby[[:space:]]+-e\b|\bdeno[[:space:]]+eval\b|\b(pwsh|powershell)(\.exe)?[[:space:]]+(-c|-Command)\b)'
if [[ -n "$dirs" && ! "$AES_ROLE" =~ ^(verifier|auditor)$ && "$subject" =~ $inline_re ]]; then
  while IFS= read -r part; do
    [[ "$part" =~ $inline_re && "$part" =~ [[:space:]\"\'=\(\`,_](\./)?${paths} ]] || continue
    aes_block -r inline-script "an inline script (node -e, python -c…) in a command that names a path this role cannot touch: the hooks cannot see what it writes." \
      "Edit or Write to change your files, Read or cat to read the others." "${BASH_REMATCH[0]}"
  done < <(tr ';|' '\n' <<< "$subject"; echo)
fi

# A role that aes-claude.sh runs has nobody to approve a command: Claude Code refused what the contracts ask for
# ("This command requires approval": aes-base.sh, aes-guard.sh, npm..., 62 times). headless.py says which commands are
# of that kind, and only those are approved here. The rest is refused with another way: Claude Code's refusal gives none.
# Where Claude Code decides by itself (bypassPermissions, auto), that goes on; it also gives its own answer to what the
# project's permissions.deny says.
if [[ -n "${AES_HEADLESS:-}" && -n "$AES_ROLE" && ! "$(aes_get '.permission_mode')" =~ ^(bypassPermissions|auto)$ ]]; then
  way="one of these: your edit tool to change files; grep, jq, sed or awk to read; the project's scripts; a temporary file in /tmp; a shorter line, with paths instead of variables. If only this command can check it, leave it out, say so in your report and go on. BLOCKED only if the contract requires it."
  (( readable )) || aes_block -r nobody-approves "nobody is here to approve a command, and this line cannot be read (a quote or a heredoc is not closed)." "$way"
  more=$(sed -nE 's/^AES_HEADLESS_ALLOW="?([^"]*)"?.*/\1/p' "$top/.claude/aes.env" 2>/dev/null | tail -n1)
  if part=$(AES_HEADLESS_ALLOW="$more" python3 "$(dirname "$0")/headless.py" "$top" "$main" <<< "$cmd" 2>/dev/null); then
    echo '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","permissionDecisionReason":"AES: a command of the role'"'"'s contract"}}'
  else
    aes_block -r nobody-approves "nobody is here to approve a command, and this is not of the kind the hook approves by itself." "$way" "$part"
  fi
fi
exit 0
