# T1 and T0 (04 §10)

## T1: defect, chore or stabilization batch
If the human asked for it in this conversation, say it back in one or two lines first (what should happen, what happens today, what you will not touch), with your questions if there are any, and wait only if something was in doubt.

Use one criterion table as the source for reproduction, expected result and evidence links. Reuse the original regression for unchanged behavior. Skip a separate acceptance plan when no acceptance tests change. A single PR for specification, checks and tasks; then the tasks and the close as in sections 3 and 4 of the skill. No new functionality: if it appears, the item moves up a track.

1. `p=$(bash .claude/scripts/aes-wt.sh open qa/<ID>)` (hotfix: `… open qa/<ID> origin/main`). Write `specs/<ID>/<ID>.md` with AES's `templates/defect.md` or `templates/stabilization-batch.md`: for each defect, severity, story of origin, correct behaviour as a `| BUG-NNN | … |` row, and reproduction. A chore carries its criterion as `| AC-01 | … |`.
2. Commit, `aes-wt.sh close qa/<ID>`, delegate to **qa** with **Q1**: each criterion gets its check (an acceptance test with the item's and the defect's tag, or a verification command `specs/<ID>/BUG-NNN.verify` or `specs/<ID>/<ID>-AC-NN.verify`) with RED confirmed. Exceptions:
   - **A part of the criterion already holds** (2.12.1, aes-todo BUG-012 P2): `red-check` asks every `@BUG-NNN` test to fail, so split it when writing the criterion. The part that already works is covered by the story of origin's regression (say so in the row: "checked by <story>'s regression"), and only the broken part carries the defect's tag.
   - **Flaky test** (the defect is a test): QA fixes it in its story's suite. Its check is `specs/<ID>/BUG-NNN.verify` starting with `# aes: no-red flaky test`, running those tests with `--repeat-each=<N from the profile>`; the plan lists the earlier failing runs.
   - **No RED possible:** the command starts with `# aes: no-red <reason>`, and the human approves it explicitly in the PR.
3. Tasks as in section 2 step 5 of the skill, grouped by surface; the `.criteria` lists `BUG-NNN` or `AC-NN`. A batch whose fixes are all QA's may have no tasks.
4. Mark `Ready`, open the PR (`qa(<ID>): …` into `dev`; hotfix: into `main`). **GATE:** the human approves severity, criteria and checks. With `AES_APPROVALS="ends"` this PR and the close are the two they approve; the tasks between them are the flow's (SKILL, "Who approves").
5. Implementation, close and gate: sections 3 and 4 of the skill. In a batch, a defect that is not fixed stays open and the gate stays closed.

## T0 (maintenance): one PR, minutes
For a change with no behaviour: dependency updates within the declared ranges (security advisories included), configuration, documentation, formatting, renames. If a decision or behaviour appears, it is a T1.
1. Add the row to `docs/backlog.md` (`CH-NNN`, track T0) and make the change on `chore/CH-NNN-<slug>` from `origin/dev`: in a worktree (`aes-wt.sh open chore/CH-NNN-<slug>`). You write it yourself only if it touches no code or tests (configuration, documentation: Write in `.aes/worktrees/`); anything under `src/`, `web/` or `tests/`, or anything that needs commands, goes to the **mechanic** with a one-paragraph brief (run `aes-items.mjs overlap CH-NNN` once the branch has the first change, or with its `.scope`: files another item is changing go in the brief as "do not edit"). The hook lets the mechanic write on `chore/<ID>-…` outside protected paths. For a change across many files (a split, a rename), publish `specs/CH-NNN/CH-NNN.scope` on the branch first, and the hook keeps the mechanic inside it.
   - **Dependencies:** the smallest update that clears the advisory, within the declared ranges (`npm audit fix` without `--force`, or the package's update in the lockfile). Run `bash ci/audit.sh` before and after and only the area's checks (the web's lint and tests); CI runs the rest.
2. Mark the row `Accepted` in the same branch and open **one** PR into `dev` (`chore(CH-NNN): …`) **with `agent-gh.sh`**, never with the human's session: the author cannot approve their own PR, and the merge is the only approval of a T0. The human's session is only for the workflows' commit (`aes-workflow.sh`).
   - **An upgrade of AES** as a T0: before it, `install-aes.sh --upgrade` lists the `.verify` checks that read what the upgrade changes. Update those first, in their own `spec/` PR (`# aes: no-red`, the human approves), merged to `dev`: CI takes `.verify` files from `dev`. Its description is the specification: what, why, the audit's output before and after, and "T0: CI is the check, your merge is the acceptance".
3. CI green → **G1** in one line. The human merges; nothing else: no story file, QA, `.verify`, verifier, close PR or retrospective. One metrics row in `docs/harness-findings.md` only if something failed.

The orchestrator of a T0 does not need the most capable model (there is no design to decide): if the session is only for this, the profile may say to start it on the standard one.

## Proportionality in T1 (2.4)
- A `.verify` that checks a rule about the code itself (comment width, a forbidden import) also goes into the stack adapter's lint, in a `spec/` PR (`aes-stack`), so `validate.sh` catches it locally (05 §13).
- The `.verify` of a chore or a defect is a few lines and checks **only what must stay true**: at close it goes into the regression suite. A check that freezes the current state (versions equal to `dev`'s, a file identical) breaks the next legitimate change.
- No `acceptance-test-plan.md` unless QA writes new acceptance tests.
- The verifier reads CI's result on the same commit (06 §9); a change with no behaviour has no manual test.
- The retrospective of a T1 without failures is its metrics row.
