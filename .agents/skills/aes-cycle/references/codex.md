# Roles in Codex CLI (06 §12, 2.15.0)

Read this when `aes-bind.sh <role> <branch>` prints a Codex binding: `codex`, `codex:<model>`, `codex@<effort>` or `codex:<model>@<effort>`. The effort is Codex's reasoning effort (`minimal`, `low`, `medium`, `high`, `xhigh`): a task's high level can raise it with the same model (`AES_BIND_PROGRAMMER_HIGH="codex:<model>@high"`) or change the model, and a task can name it in its **Model level:** field (2.15.1).

- **Do not use the subagent or `aes-wt.sh delegate`.** Run, **in the background**, and wait for its notification:
  `bash .claude/scripts/aes-codex.sh run <role> <branch> -- "<template Q1/P1/R2 with its data>"`
- The script opens the worktree, puts the role's contract in the prompt, and runs Codex in its sandbox. AES's hooks are called through `.codex/hooks.json`. It then checks that those hooks really ran, applies the end-of-role gate (resuming once), records the tokens, and returns the role's report. What follows (commits, publishing, PR, CI, verifier) is the same as with a subagent.
- Codex runs on the human's ChatGPT plan (`codex login`). Its limits are the plan's: a usage limit ends the run with exit 4.
- The verifier can run in Codex too (2.19.0). **Recommended:** a family other than the programmer's, because a model reviewing its own kind of mistakes catches fewer of them. The human decides, and `aes-doctor.sh` only warns.

| Exit code | Meaning | What you do |
|---|---|---|
| 0 | The role finished and passed the gate | Continue |
| 3 | Gate red, the role reported BLOCKED, **or AES's hooks never ran** (`hooks-missing`) | A BLOCKED report. For `hooks-missing`, tell the human: nothing checked the role's writes, so its work is not trusted until the hooks run |
| 4 | Codex failed (not signed in, the plan's usage limit, network, an incompatible version) | Tell the human; do not switch the binding without asking |
| 6 | Not run: servers listening on `AES_PORTS` | Ask the human to stop them |

- `bash .claude/scripts/aes-codex.sh check` shows whether Codex is installed and signed in, and whether it accepts the options used. `aes-doctor.sh` runs it when a role is bound to Codex.
- **The sandbox** (`AES_CODEX_SANDBOX`) is `workspace-write` by default: the worktree, the repository's git directory (to commit) and `AES_CODEX_ADD_DIRS`, with network for downloads. If the build needs more, the human can choose `danger-full-access`; then AES's hooks are the only check, as with a Claude Code subagent.
