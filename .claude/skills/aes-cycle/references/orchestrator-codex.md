# Codex as the orchestrator (2.21.0)

Read this when you, the orchestrator, are not Claude Code: Codex CLI, opened in the project's main checkout.
Everything in `SKILL.md` holds. What changes is how the roles run, because you have no subagents.

## Before the first item
- `bash .claude/scripts/aes-doctor.sh`: it checks each harness the bindings use. A role bound to `claude…`
  needs `claude` on this machine, signed in: `bash .claude/scripts/aes-claude.sh check`.
- AES's hooks must run for you. Codex runs a project's hooks only once trusted: open `/hooks` once and trust
  them. Check: ask for something they refuse (writing a file in `src/`): it must be blocked.

## Delegating
1. `bash .claude/scripts/aes-bind.sh <role> <branch>`.
2. Prepare the branch as `SKILL.md` says (the delegation template, `.aes/<role>-pending.md` when the template
   asks for one).
3. Run the role's script **in the background** and wait for it to end (they take minutes):
   - `claude…` → `bash .claude/scripts/aes-claude.sh run <role> <branch> [-- <instructions>]`
   - `codex…` → `bash .claude/scripts/aes-codex.sh run <role> <branch> [-- <instructions>]`
   - `opencode:…` → `bash .claude/scripts/aes-oc.sh run <role> <branch> [-- <instructions>]`
4. Its output is the role's report, its gate status and its usage. Exit 0: the role finished and passed its
   gate. Exit 3: gate red or BLOCKED; read the report and act as `SKILL.md` says for that case. Exit 4: the
   harness failed (not signed in, a usage limit): say so to the human; binding the role elsewhere for now is
   the human's call.

What you give each role is what its template says, as with subagents: nothing of your reasoning or of another
role's report.

## What is different from Claude Code
- No `isolation: "worktree"`: the script opens the worktree (`aes-wt.sh`) and closes it when it is clean.
- No `SubagentStop` hook: the script applies the end-of-role gate itself and resumes the role once if it fails.
- Costs: each script writes its line in `.aes/costs.csv`. A Claude role run with `claude -p` draws, on a
  subscription plan, from its Agent SDK credit, apart from interactive use.
- The verifier is a role like the others: the same script for its binding.
