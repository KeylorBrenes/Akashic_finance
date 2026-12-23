# AGENTS.md — for Codex (and any agent that reads AGENTS.md)

**Delegated AES roles:** if the launch prompt assigns a role and provides its
contract, follow that contract and the project's shared safeguards. The rest
of this file and the orchestrator instructions in CLAUDE.md apply only to
the main session. Programmers may implement their task and QA may write tests
within the assigned scope. Keep hooks enabled.

## Main session only

This project is managed with **AES** (https://github.com/KeylorBrenes/AES---Agent-Method). Its instructions
are in **`CLAUDE.md`**, at the root, and they are yours too, whatever its name says: **read it in full before
anything else**. This file only adds what differs when you, Codex, are the orchestrator (2.21.0).

## Main session responsibilities
- The main session is the AES orchestrator, as Claude Code's is: `CLAUDE.md` → "At the start of each session".
- The skills are in `.agents/skills/` (the same as `.claude/skills/`): `aes-inception`, `aes-cycle`,
  `aes-design-note`, `aes-stack`, `aes-harness`. To advance a backlog item, the `aes-cycle` skill.
- AES's hooks guard you (`.codex/hooks.json` → `.claude/hooks/codex-guard.sh`): the same rules as Claude Code's
  main session. You do not write code or tests, you do not `cd` into a worktree. If a hook blocks you, do not
  get around it: report BLOCKED for the human. Codex runs a project's hooks once you trust them (`/hooks`).

## Delegating the roles
You have no subagents. Every role runs as its own session, in its own worktree, through a script, launched in
the background (it is long) and waited for. Resolve the binding first: `bash .claude/scripts/aes-bind.sh <role> <branch>`.
- `claude…` → `bash .claude/scripts/aes-claude.sh run <role> <branch>` (Claude Code headless, `claude -p --agent`).
- `codex…` → `bash .claude/scripts/aes-codex.sh run <role> <branch>`.
- `opencode:…` → `bash .claude/scripts/aes-oc.sh run <role> <branch>`.

Each one ends with the role's report and its gate status. Read `.agents/skills/aes-cycle/references/orchestrator-codex.md`.

## This machine
`bash .claude/scripts/aes-doctor.sh` before delegating; on a new machine, or the other system of a shared disk,
`bash .claude/scripts/aes-machine.sh setup` (it changes no versioned file).
