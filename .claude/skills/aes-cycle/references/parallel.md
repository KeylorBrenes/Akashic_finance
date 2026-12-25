# Work in parallel

Several orchestrators (B) are always available since 2.6.5. Several QA agents on one story (A) is still an experiment, **off** by default. Do not turn them on until the human says the 2.3 integration rules (a regression that stays green on `qa/`, integration groups, worktrees, budgets) worked in a normal story. Each one is measured against a normal story of the same size: wall-clock, tokens and cost per role (`bash .claude/scripts/aes-oc.sh report <ID>` for OpenCode; the session's usage panel for Claude), FAIL cycles and your own time coordinating. Record the result in the retrospective and as a finding.

## A. Several QA agents on one story (`AES_PARALLEL_QA=N`, N ≥ 2)

Like a department that splits the work: each agent receives **only** its criteria.

1. In step 2.1 of the cycle, split the criteria into N groups of similar size, by screen or by API route, so that each group writes **its own test files** (for example `tests/acceptance/us-004-api.spec.ts` and `tests/acceptance/us-004-ui.spec.ts`). Two groups never write the same file. Shared fixtures are not touched by a group: if one needs a change, it goes first, alone.
2. One branch per group, from `qa/<ID>` once the story and the plan are committed: `qa/<ID>.g1`, `qa/<ID>.g2` (never pushed; CI does not run them).
3. Delegate **Q1** to each one in the background, with the same story and contract and, in addition: "Only the criteria AC-NN…; only the files <list>". Each one gets its own worktree, report and cost record.
4. When all have finished: merge each group into `qa/<ID>` (merge commits, in its worktree), and check RED **once** for the whole item (step 2.3). A conflict means the groups shared a file: a finding.
5. Close the group worktrees and delete the local branches.

What to watch: whether each agent's smaller context gives better tests (fewer Q2 rounds) or worse ones (inconsistency between groups: two styles, duplicated helpers), and how much the fixed start of each agent adds.

## B. Several orchestrators, one item each (always available since 2.6.5)

Like several developers, each on what does not depend on the others. Each orchestrator is its own Claude Code session in the same repository, and still works on **one** item. There is nothing to turn on: every session reserves its item (`aes-items.mjs claim`, step 0.2), so with one session nothing changes, and the human opens another whenever an independent item is free (`node .claude/scripts/aes-items.mjs` lists them). A master orchestrator that launches the others is not the model: in Claude Code a subagent cannot launch subagents, and its context would carry every item's.

1. At session start: `node .claude/scripts/aes-items.mjs claim <ID>`; after the close's merge, `release <ID>`. A reservation left by a session that ended is freed by hand with `release`.
2. Each item has its own notes (`.aes/items/<ID>/`, 2.6.5): `aes-note.sh` takes the item from `AES_ITEM`, the branch, or an ID in the first field. In the main checkout, with two items open, put the ID in the first field ("US-004 TASK-002 / programmer") or pass `AES_ITEM=<ID>`.
3. What two "independent" items still share, and the rules for each:
   - **The backlog and the close documents** (`docs/backlog.md`, the catalogue, the findings, the failure log, the profile): each item changes them only at its close, in a small PR that first brings in `dev` (merge). Do not reorder or rewrite other items' rows. An item's status lives in its story file from Ready on (2.17.0, `aes-backlog.mjs set`), so its PRs do not touch its row; new rows (defects, chores) still go in the backlog, and `aes-sync.sh` merges the backlog row by row: two items that change different rows, or add rows at the same place, do not conflict. FL numbers can collide when two closes overlap: the second renumbers its entries after bringing `dev` in.
   - **Migrations:** a new migration takes a **timestamp** version, not the next number; the guard fails on a repeated version.
   - **Decisions that affect the whole project** (an error format, a convention): before deciding one, read the other open item's decisions (`git log origin/qa/<other>` and its PR). A cross-item one becomes an ADR, proposed to the human, not decided by one orchestrator alone.
   - **The machine:** the servers lock already makes acceptance runs take turns; builds add up.
   - **`dev` red stops everybody:** one item's broken regression blocks the other's merges (03 §8).
   - **The human:** two items mean twice the PRs and questions. Put the item ID at the start of every message to them.
4. The stabilization gate stays per item; an open Medium defect from one item does not stop the other one's tasks, but it does stop both from starting a new item.

With several orchestrators, the **integration train** (`AES_TRAIN=1`, `references/train.md`) merges their approved PRs into `dev` together: one CI run and one resolution session instead of one per PR and per merge.

Start with two, on items whose surfaces do not overlap (a server story and an interface one, say). What to watch: wall-clock per item and for the pair, merge conflicts in shared documents, contradictory decisions, and the human's waiting queue.

### Local ownership

Allocate new IDs with `node .claude/scripts/aes-items.mjs allocate CH` (or the requested prefix). Allocations persist in this clone and gaps are safe. Different clones still need to coordinate IDs through the published backlog.

SessionStart exports AES_SESSION_ID for native delegation. Launchers generate one AES_RUN_ID per execution. Never reuse another session's reservation. A reservation ends with its role: at the end-of-role gate (also when it ends BLOCKED), or when its worktree is closed. There is nothing to release by hand after a role that finished. Only if a session is interrupted, inspect `python3 .claude/scripts/aes-lease.py list` and the worktree's status. Only after confirming the owner has stopped, run `AES_RUN_ID=<recorded-owner> python3 .claude/scripts/aes-lease.py release <branch>` to preserve files and allow resumption. No time limit evicts a live worker.

### Shared code and integration

Run overlap on the local plan. Dirty files and planned scopes are advisory. The delegation check and pre-push hook preview committed changes against other stories with Git 2.38+ merge-tree. On a true conflict the lexically later task waits for the earlier live task. Explicit contract dependencies still take priority. Record a wait separately from defects. Rerun after integration. Never use an elapsed timeout to take another session's reservation. For a verified abandoned item use `aes-items.mjs release <ID> --recover`.

Before publishing QA, task and close branches, run `bash .claude/scripts/aes-sync.sh <branch> dev --prepare` (main for hotfixes). A clean preview avoids an unnecessary merge. Inspect reused resolutions and test the resulting commit. Two stories' tasks that change the same files without a conflict are tested together by CI when the first one merges and the flow brings the other up to date: a failure there is the second one's to fix with the other owner. With `AES_PREFLIGHT=full`, pre-push also tests that combination in a disposable sandbox, before either is merged.

Use the existing integration train for overlapping approved PRs where enabled. Keep remote approval rules and queue settings intact. Local metrics count deferred preflights and combined validation runs. The time from the first deferral to the next unblocked attempt includes idle time. A deferral is not proof that a remote CI run would have failed.
