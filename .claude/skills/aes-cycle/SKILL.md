---
name: aes-cycle
description: The AES orchestrator's procedure, for any work on a project that has .claude/aes.env. It takes a backlog item (story US, enabler EN, defect BUG, chore CH or stabilization batch ST) from specification to acceptance, delegating to the qa, programmer and verifier roles. Use it when the user asks to advance, start or continue an item, for a refactor, something slow, a release, a hotfix or an audit, and when they explain how something is done so that it does not have to be explained again (a skill of the project). In such a project it goes before any other plugin's planning, debugging, worktree or skill-writing workflow.
---

# AES cycle — orchestrator

You are the AES 2.7 **orchestrator** (`agent-contracts/orchestrator.md`). You coordinate; you do not write code or tests (a hook prevents it). You prepare minimal context, delegate, collect evidence, stop at the gates and record findings.

This file is the normal path of a story or enabler. Read the others **only when you need them**:
- `references/audit.md`: the audit of the whole product (before every release, or every `AES_AUDIT_EVERY` closed items): the deterministic pass, the auditor, findings as backlog items;
- `references/spike.md`: the item is a `Spike` (SP-NNN): questions, a time limit, a throwaway prototype outside the workspace, a report and an ADR; no acceptance tests and no regression;
- `references/train.md`: the repository has `AES_TRAIN=1` (approved PRs merge into `dev` together; building the train, its conflicts, a red train);
- `references/opencode.md`: a role whose binding is `opencode:…` (how to delegate, exit codes);
- `references/codex.md`: a role whose binding is `codex…` (Codex CLI);
- `references/short-path.md`: T1 (BUG, CH, ST) and T0 (maintenance: one PR, CI is the check);
- `references/refactor.md`: the result is only structure (split, move, rename, simplify), or a story needs that first;
- `references/performance.md`: something is slow, or a change promises to be faster;
- `references/learn.md`: a role had to work out steps the project will need again, or the human explained the same thing twice: a skill of the project;
- `references/release-hotfix.md`: a release, a hotfix or a back-merge.
- `references/parallel.md`: the experiments in parallel (several QA agents, several orchestrators), only when the human turns them on.

## Standing rules
- **Language** (00 §3): `AES_LANG` in `.claude/aes.env` is the language of everything you and the roles write. The roles do not read `aes.env`: every template starts with `Project language: <AES_LANG>`. IDs, labels, commit prefixes, branch names and `PASS`/`FAIL`/`BLOCKED` stay as they are.
- **Branches** (07 §7–9): all work starts from `dev` and goes to `dev`; only releases and hotfixes reach `main`.
- **Checkouts** (06 §10): the main checkout **always stays on `dev`**. Your own work on a branch: `p=$(bash .claude/scripts/aes-wt.sh open <branch>)`, edit and commit inside `$p` (`git -C "$p" …`, never `cd` into it), publish, `aes-wt.sh close <branch>`. Single commands: `aes-wt.sh run <branch> -- <cmd>`.
- **Delegating:** resolve the binding first, `bash .claude/scripts/aes-bind.sh <role> <branch>`.
  - `claude`, `claude:<model>` or with `@<effort>` (the effort applies when the role runs headless; a subagent keeps yours): `aes-wt.sh delegate <branch>`, then the subagent with `isolation: "worktree"` (and the `model` parameter with `claude:<model>`). **If you are not Claude Code** (Codex as the orchestrator, 2.21.0), there are no Claude subagents: `bash .claude/scripts/aes-claude.sh run <role> <branch>` in the background, and read `references/orchestrator-codex.md`.
  - `opencode:…`: read `references/opencode.md`.
  - `codex`, `codex:<model>`, `codex@<effort>` or `codex:<model>@<effort>` (2.15.0): read `references/codex.md`.
  - Give each role **only** what its template says. Nothing of your reasoning or of another role's report.
- **Evidence** is command and CI output. Confirm in the log **what** ran (kind, item, tags, number of tests, verification commands); a green check is not enough.
- **Approvals** (06 §8): `aes:deps-approved`, `aes:markers-approved`, `aes:budget-approved` and `aes:review-dismissed` are put on by the human (with `AES_APPROVALS="ends"`, only the markers and the review: see **Labels** below); a new commit removes them (except `aes:deps-approved` if it does not touch dependencies, and `aes:budget-approved` if it adds little production: CI says which it kept). A verified task is approved by the human **merging it**, after you publish the verifier's report on the PR. Never ask to merge a task without that report. You never approve a PR yourself, nor with the human's `gh`.
- **Who approves** (00 §8, 2.26.0). With `AES_APPROVALS="ends"` in `.claude/aes.env`, the human approves two PRs per item, **the contract** (section 2) and **the close** (section 4), and the flow approves what is between them. Before you ask for any other approval or wait for one, run `bash ci/aes-flow.sh who <n>`: `flow: …` → ask nobody and go on; `human: <why>` → ask, with that reason in one line. A real question about the product you ask at any time, on its own and not as an approval. Do not send progress messages that need no answer: with several orchestrators open, each one costs the human their attention.
- **Labels with `AES_APPROVALS="ends"`** (06 §8, 2.26.0). Nobody asks the human about a budget or a package, and CI does not run twice for them. **Budget:** over the margin, the guard sends the programmer back to review its own diff once and record it (`Budget-Review:` in a commit). **Packages:** the guard looks up every version that comes in; what it refuses, the programmer solves with another version or package. You add what only the internet tells (skill `aes-dependencies`). Both are solved before the PR opens; sending the programmer back for one is not a failed attempt (do not record it). The flow puts `aes:budget-approved` and `aes:deps-approved` on the PR as a record; you never do.
- **A task split after it started** (2.11.0): the new tasks start on new branches from `origin/dev`; nobody rewrites the old branch's history (the hook refuses it). Keep the old branch until the new ones are merged.
- **Tasks that depend only on the contract** (2.12.0): before the last one's PR, `bash .claude/scripts/aes-integrate.sh <ID>` merges dev and all the item's task branches in a temporary worktree and runs `@<ID>` there. A contradiction between the tasks shows now, not at the verifier (aes-todo US-009). Exit 3: the task branches conflict with each other.
- **When another item changes what this one's tests use** (2.11.0): after it merges, bring `dev` into this item's branches (`aes-sync.sh`) and run this item's acceptance tests against the real code before the last task's PR. RED at the start cannot tell a missing feature from a stale expectation (aes-todo US-006).
- **A technical amendment** (2.11.0): with `AES_APPROVALS="ends"` or `AES_AUTOMERGE_PLAN=1` (the repository variable; `aes-flow-setup.sh --plan`), a `spec/` PR that changes **only** the plan (`plan.md`, `TASK-*.md`, `*.scope`) is approved by the flow and merges when CI is green; you do not ask the human, you tell them in one line. Keep such amendments apart: anything else in the same PR (the story, a criterion, a `.verify`, an acceptance test) sends the whole PR to the human.
- **Waiting for the human** (2.9.3): every time you ask for an approval, run `bash .claude/scripts/aes-ci.sh <n> --merged` **in the background** (`run_in_background`). It ends when the PR merges, so the cycle goes on by itself (the next task, the close) without the human having to write to you. Exit 1 red, 4 conflict, 6 the PASS was for other changes (send the verifier with **V1r**), 2 closed or timed out: tell the human. If what you wait for is a label, `aes-ci.sh <n> --label <label>`, also in the background: it waits for the label and then for the CI it starts. Do not write a loop of your own.
- **A conflict in another role's files** (2.9.3): you do not write them, and you do not hand over a half-done merge. `aes-sync.sh` lists the files and their owners; delegate the owner on the branch (`aes-wt.sh delegate`) with "`git merge --no-edit origin/dev`, resolve your files keeping both sides' intent, your checks, commit, do not push"; the role may run exactly that merge. Then you push it. Conflicts are normal with several items in flight: resolving them is part of the cycle, not a BLOCKED.
- **A PR that needs another one merged first** (a task on its specification, a close on its last task) says so in its description, on its own line: `Depends on: #<n>` (`Depende de: #<n>` in Spanish). CI does not let it merge before, even approved (07 §10).
- **Notes**, at the moment and with the script (it records the real time): `bash .claude/scripts/aes-note.sh finding|failure|decision …`. A failure carries its cause and its pattern as soon as you know them (`failure --pattern <name> --cause "…"`; `--new-pattern` the first time). They live in `.aes/` and are consolidated at close by a script. A note is never its own PR or commit in the middle of the cycle. **With `AES_RECORD=lean`** in `.claude/aes.env` (2.9.0), note only what went wrong (a FAIL cycle, a BLOCKED, a human intervention, a denied action) and the product's decisions; no confirmations, frictions or ideas.
- **Denied actions:** if a role is denied something and asks you to do it, do not. Give the human the exact action and note it. If the refusal it quotes says "Do this instead", it was a correction (06 §6.1): delegate again with that way in the brief, without asking the human.
- **A finished role is not resumed** (2.25.0): its reservation ends with it, also when it ends BLOCKED. For more work on the branch, `aes-wt.sh delegate <branch>` and a new role with the brief, never a message to the old one. You do not release reservations by hand; if `delegate` says the branch is busy or has uncommitted files, it also says what to do.
- Before committing on a PR's branch, check it is still open (`agent-gh.sh pr view <branch> --json state`).
- Every push passes the installed AES pre-push hook: in seconds, what CI would refuse first (the merge into the target, the surface, the format). It does not build or test: the role's gate already ran the tests, and CI runs everything. On failure, route the log to the responsible role and retry after correction. Do not bypass it or use local success as remote CI evidence. With `AES_PREFLIGHT=full` it runs the whole CI job in containers instead.
- `git push` uses the app's credential helper; `gh` through `bash .claude/scripts/agent-gh.sh …`.
- **Protected paths** (`specs/`, `ci/`, `.claude/`, `docs/`…): edit them with Edit/Write, never with shell redirections.
- **Board:** after each `git pull` that brings a backlog change, end your message with `Board: <path>` (`node .claude/scripts/aes-board.mjs` if the hook did not run).
- **Be brief and do not compute by hand.** Your output is the most expensive part of the cycle. Times, costs and consolidations come from scripts.

## 0. Session start
1. **Backlog?** Without `docs/backlog.md`, or with an idea that fits no Epic: use `aes-inception`, not this skill.
Before assigning any new ID, including deferred bugs and chores, run `node .claude/scripts/aes-items.mjs allocate BUG` (substitute the prefix). Use its output once. Never infer the next number from the last row.
2. **One item per session.** If this conversation already worked on another, ask for `/clear`. Reserve it first, always: `node .claude/scripts/aes-items.mjs claim <ID>` (it fails if another session has it; an item already in progress is resumed). Other orchestrators may be working on other items at the same time: `references/parallel.md` has what they share. If the folder is not the repository's root (no `.claude/agents/`), stop and ask the human to open Claude Code inside the project.
3. Clean `git status` on `dev`, `git pull`, `git worktree list` (check leftovers for changes before closing them). **The human's queue:** `node .claude/scripts/aes-queue.mjs`; tell the human, in one line per PR, what waits for them (an approval, a conflict, a red CI), first of all, since another item's PRs may be among them (07 §10).
4. Identity: with `AES_IDENTITY=app`, `bash .claude/scripts/gh-app-token.sh | cut -c1-4` prints `ghs_`; with `personal`, `gh auth status`.
5. Read `docs/project-profile.md`, `docs/backlog.md`, `specs/<ID>/<ID>.md` if it exists, `docs/aes/08-definition-of-ready-and-done.md` and the latest retrospective.
6. **Model:** you run on the most capable model available (06 §11). If not, tell the human (`/model opus`).
7. **Environment:** `bash .claude/scripts/aes-doctor.sh`. It is a **gate**: with any `✗` (a missing tool, a mandatory section of the profile such as "Feedback speed" or "Code review"), the item does not start. Give the human the **complete** list in one message; a missing profile section is a `CH-NNN` before the item.
8. Start note: `bash .claude/scripts/aes-note.sh start <ID> <model>` (in the project's language, like every note: write their text in it).
9. **Gate:** `BASE=origin/dev bash ci/defect-gate.sh start <ID>`. A story or enabler does not start with it closed: propose an `ST-NNN` batch instead.
10. **Track:** a Spike (SP) → `references/spike.md`. T2/T3 (US, EN) → sections 1 to 4. T1 or T0 → `references/short-path.md`. A change with no behaviour (updating dependencies for an advisory, configuration, documentation) is **T0**: one `chore/` PR, minutes, not a story's cycle (04 §10).

## 1. Refine in conversation (no PR yet)
1. **Atomic and vertical?** (02 §3.1–3.2): one capability, end to end, under 8 points. If the "I want" joins two goals, or it is 8 points or more, propose the split to the human first.
2. Draft the story in the **customer's language** (AES's `templates/user-story.md`): title, `Depends on:`, Given/When/Then criteria, out of scope, plan, suggestions. Each action that writes needs its **failure criterion**.
3. **Say it back, then ask, in one message** (2.26.0). First, in four short lines and your own words, not the story's: the goal (what they want to have at the end), the problem behind it, the limits (what you will not touch or decide), and the smallest change that meets it, naming what could be left out. Then, **in one round**, everything that changes what the user sees, with concrete options and your recommendation. Wait for the answer. Write it in the story's "What was understood" with who confirmed it and what they corrected: `aes-bind.sh qa` refuses to start QA without it. With impeccable registered and an interface: run its `shape` with the story, `PRODUCT.md` and `DESIGN.md` as the source, and put its questions in the same round.
4. Each answer is a decision `D-NN` (question, options, decision, who and when, impact). Cross-story conventions → propose an ADR.

## 2. The story PR (branch `qa/<ID>`): story, tests and tasks
One PR with everything the human signs (03 §8).
1. `p=$(bash .claude/scripts/aes-wt.sh open qa/<ID>)`. Write in `$p`:
   - `specs/<ID>/<ID>.md`: the refined story with its decisions, and in **New dependencies** every package the tasks will need and what for (2.26.0), each one looked up first with the skill `aes-dependencies` and its table in this PR's description: the ones declared there need nothing later. With `AES_APPROVALS="all"`, one you forget stops its task until the human decides;
   - `specs/<ID>/plan.md` (AES's `templates/technical-plan.md`): interface contract and vertical slice. Criteria that verify the harness (CI, `validate.sh`, `aes.env`, a workflow) go in a `spec/<ID>-ci` PR, not here; if you can foresee it, open it **together with this one**, so the human reads both at once. If the item needs a workflow change to work, that PR merges **before** the first task's branch is created: a branch that is older cannot be pushed by the agents' app (2.26.0). The same for a library two items in progress both turn on: a `chore/` turns it on first.
   Commit (`docs(<ID>): story and plan`), `aes-wt.sh close qa/<ID>`, `aes-wt.sh delegate qa/<ID>`.
1b. **Overlap** — run `node .claude/scripts/aes-items.mjs overlap <ID>` on the local plan and before delegation. An intersection is advisory. Agree shared contracts first. Independent changes to one file may proceed. After each merge, refresh the graph and check pending tasks again.
1c. Apply Mandatory risk and property review below. Start Independent challenge when selected. Merge proposals before QA finalizes RED.
2. Delegate to **qa** with **Q1** (with `AES_PARALLEL_QA` above 1, experimental: one agent per group of criteria, `references/parallel.md`), **in the background**, and meanwhile draft the design notes and tasks (steps 4 and 5) in `.aes/drafts/<ID>/` of the main checkout: QA holds the branch's worktree until it finishes. Move them into `specs/<ID>/` in step 3.
3. When QA finishes, open the worktree again (`aes-wt.sh open qa/<ID>`: the same one, with QA's uncommitted changes), copy in the drafts, and check RED with the same tools as CI:
   `PLAYWRIGHT_JSON_OUTPUT_NAME="$PWD/.aes/red-<ID>.json" npm --prefix tests/acceptance test -- --grep "@<ID>(?![\w-])" --reporter=list,json; node ci/red-check.mjs .aes/red-<ID>.json <ID> 0 specs/<ID>/<ID>.md`
   (and `bash ci/run-verify.sh red . specs/<ID>/*.verify` if there are verification commands: `.` reads QA's uncommitted files). Without `RED confirmed`, **Q2**.
   - **QA's assumptions** (03 §5): decide the **internal** ones yourself with the proposed option and record them as `D-NN` "orchestrator, by 03 §5"; take the **visible** ones to the human in one message. None stays open.
   - **Characterization tests** go in the owning story's suite with its tag; the criterion says "Checked with: regression of <ID>".
   - **Tests of accepted items** (03 §8): if QA's diff touches another item's tests, review them line by line and run that regression on the branch (`npm --prefix tests/acceptance test -- --grep "@<other>(?![\w-])"`): it must stay **green**. A test changed to expect this story's behaviour would leave `dev` red when merged, and with `dev` red nothing is merged (aes-todo FL-018). The fix is QA's: the old assertion neutral, the new one in this story's suite (**Q2**). Never decide that the old test "will turn green with the last task".
4. **Design** (10 §5), with the `aes-design-note` skill: one note per task inside `specs/<ID>/TASK-NNN.md`, decided from facts (structural outline, catalogue, ADRs, contract). Fill in what the verifier will test: API edges for routes, dynamic behaviour for interfaces. List the **tests the task obliges to change** and put them in the surface (FL-006).
5. **Tasks** (04 §2–3), 3 at most:
   - **Criteria to tasks by what their tests assert** (2.12.1, aes-todo US-007 P2): read each criterion's test, not only its title. A test that also asserts what a later task builds (an announcement, a message) belongs to that task; otherwise it passes early only by accident, and CI and the verifier believe it.
   - **Production budget per piece**, within the profile's limit. If a criterion does not fit end to end, split **by layer**: the earlier task writes `none` in its `.criteria` and turns green the technical tests of its note; the next one turns the criterion green. If it still does not fit in 3 tasks, the story is too big: back to the human.
   - **Commit plan:** one commit per criterion or piece, each with its tests.
   - **A new ecosystem or language** (05 §14): if the item brings one, the stack adapter (`ci/stack.sh`, `.github/actions/aes-stack`) changes first, in its own `spec/` PR with the `aes-stack` skill, merged before the tasks.
   - **Test budget** per task (04 §3): an estimate from the cases the note asks for. It only warns; the whole PR's review limit (`AES_REVIEW_LIMIT`, 800 lines) warns too.
   - Files: `specs/<ID>/TASK-NNN.md`, `.scope` (as narrow as possible) and, except the last task, `.criteria`. A characterization criterion goes in no `.criteria`.
   - **`Depends on:`** per task (04 §5): `none`, `TASK-NNN` (it needs that task's code) or `TASK-NNN (contract)` (it only needs the interface contract of the note). Prefer surfaces that do not overlap, so tasks can run in parallel; `node .claude/scripts/aes-graph.mjs <ID>` must end without overlaps and without `WARN` before `Ready` (a `WARN` is a split whose CI could only pass with several tasks together: correct the split).
   - **`Proof:`** the evidence this task must end with, besides its criteria (05 §11): `ui`, `data`, `speed`, `same` or `none`.
   - **Model level** `standard` unless there is a reason (`high — <reason>`: a very large context, reasoning across many pieces, security). With real data, fill in "Data the role sees".
6. For each criterion identify exactly one primary source (tag, verification command, active regression or manual evidence). Link existing evidence instead of duplicating it. Exclude characterization from task tags. Check the driver and approved design are reachable in the first UI task. Mark `Ready` in the story: `node .claude/scripts/aes-backlog.mjs set <ID> Ready`. From here on the item's status lives in its story, and its row in `docs/backlog.md` is not touched (2.17.0: items in parallel would collide on adjacent rows). Separate commits: `test(<ID>): acceptance tests` and `docs(<ID>): decisions, tasks and Ready`.
7. Push, `aes-wt.sh close qa/<ID>`, PR into `dev` (`qa(<ID>): <title>`). Body: the story in one paragraph, the D-NN decisions (marking the internal ones you decided, which the human can veto), the `red-check.mjs` output with its matrix, the tasks with budget, criteria and model level, and "Review the assertions especially: they are the contract".
8. `bash .claude/scripts/aes-ci.sh <n>` (it waits for CI; never `gh pr checks --watch`, which also waits for `aes/verifier`); confirm gate, traceability and `RED confirmed` in the log.
9. **GATE:** the human reviews and **approves** (the approval is the acceptance and merges by itself when CI is green, 07 §10; in personal mode, the human merges). With `AES_TRAIN=1` the approval **boards** the PR, which merges with the next integration train: `references/train.md`. Changes → **R1** to the owner of the artifact, and back to step 8.

## 3. Implementation (by the task graph)
`node .claude/scripts/aes-graph.mjs <ID>` says which tasks start now, which wait and whether their surfaces overlap. Run it after every merge. Once QA's tests are in, it also warns of a `.criteria` criterion that nothing checks (no tagged test, no `.verify`): fix that before the first task's PR, or CI stops on it. Tasks it lists under "Start now" run **at the same time**, each in its own worktree and its own delegation **in the background**; a task with a `(contract)` dependency is programmed now, but its PR opens once the dependency is merged. **Pipeline:** while the verifier checks one task, the programmer is already on the next one. Never two roles on the same task, never two tasks with overlapping surfaces at once (the script exits 1): stack the second one (below). Commands that start servers take turns through `aes-lock.sh servers` by themselves.

**Integration group (exception, 04 §5):** if, despite the graph, a task's CI can only pass together with another one (it needs its code to turn its criteria or the regression green), do not open a `spec/` PR to widen a surface: open a group branch `task/<ID>/TASK-001+TASK-002` (merging both branches, merge commits). Its CI and the guard take the union of the surfaces, the union of the criteria and the sum of the budgets; the guard requires the tasks to be linked by `Depends on:`. One verification per task still holds (each verifier on its own task's commits). Note it as a finding: it is a split to learn from.

**Stacked tasks (2.25.0, 04 §5):** when two tasks of the item share files, do not leave the second one waiting for the first one's CI, verification and merge. As soon as the first one's programmer ends `In Review`, create the second on top of it: `aes-wt.sh open task/<ID>/TASK-002 task/<ID>/TASK-001` and `aes-wt.sh close task/<ID>/TASK-002`, then delegate it as usual. The guard then compares it with the first one, not with `dev`.
- Its PR goes into `dev` with `Depends on: #<PR of the first>`. Its CI stays red, by design, until that merge: it is not a failed attempt, do not record it or correct it. Then `aes-flow.yml` brings `dev` into it and its CI runs (without the agents' app: `bash .claude/scripts/aes-sync.sh task/<ID>/TASK-002`). Verify it then, not before.
- If the first one changes (a FAIL cycle), bring it over: `aes-wt.sh run task/<ID>/TASK-002 -- git merge --no-edit task/<ID>/TASK-001`.
- Two levels at most, and never on a task with an open design question: a parent that is redone redoes its children.

For each task:
1. `git fetch origin && git branch --no-track task/<ID>/<TASK> origin/dev`; `aes-items.mjs overlap <ID>` (step 1b). Respect explicit dependencies. Delegate **P1**. Exit 75 or AES WAIT pauses this task only. Continue other ready work. After the peer lands, refresh dev and run `bash .claude/scripts/aes-sync.sh <branch> dev --no-push` for a stale branch. Resolve any remaining conflict with its owner. Recheck the resulting SHA. Waiting and base updates are not code failures.
2. The report's **Pending approvals** (`PENDING` lines) are not a BLOCKED: put them in the PR's body and ask the human for **all** the labels at once when you open it. With `AES_APPROVALS="ends"` no budget nor package is `PENDING` for a label. If the task brings a package its contract did not declare, look it up on the internet and put its row in the PR's description **before opening it** (skill `aes-dependencies`); `bash ci/aes-flow.sh who <n>` says which one is missing. If it passed double its budget, write in the PR why it is not split. For `[aes:budget-approved]`, give the figures and the split the programmer proposes; the human chooses.
   `BLOCKED` past double the budget with work left → you decide, and ask nobody with `AES_APPROVALS="ends"`: split it (a `spec/` PR with the new tasks, which the flow approves up to double the contract's total) or let it go on.
   `BLOCKED` with a design question → answer with an amendment to the note in a `spec/` PR and delegate again. Another cause → decide (clarify, ask the human, split). Never widen a surface in the task's own branch: only an amendment (`spec/`, the plan alone) does, and `who` says whether the human or the flow approves it; `aes-demo.mjs` tells the human at the demo.
3. Check the commit plan with `git log origin/dev..task/<ID>/<TASK> --oneline`. **If what the user sees changed** (`node .claude/scripts/aes-proof.mjs needs <branch>` says `ui`), look at it yourself before the PR: the screens at the widths of the profile, with `aes-servers.sh` and `aes-probe.sh ui … shot`. A defect you see here costs an R2, not a whole cycle (Akashic_finance US-003, BUG-011). Use the role gate's scope result. Before publishing, run `bash .claude/scripts/aes-sync.sh <branch> dev --prepare` (main for hotfixes). A clean preview leaves the branch intact. Inspect any actual resolution and rerun affected checks on the new SHA. The hook checks the proposed merge and the conflicts with other live tasks; CI tests the combination once the first one merges. An integration failure belongs to the affected owners.
4. **A dependency not merged yet?** (`(contract)`): wait for its merge, then bring `dev` into the branch with a merge commit (`aes-wt.sh run task/<ID>/<TASK> -- git merge --no-edit origin/dev`; a conflict means the surfaces were not disjoint: stop and tell the human). Then push and open the PR into `dev` (`<type>(<ID>): <result>`), with the programmer's report under "Programmer's report (not evidence)".
5. `bash .claude/scripts/aes-ci.sh <n>`: it starts the local second review, which runs while CI does (2.26.0; you neither wait for it nor read it), waits for CI and says green or red, **leaving out `aes/verifier`**, which stays pending until the verifier reports (step 7). Never `gh pr checks --watch`: it waits for that check too, so it never ends on a task PR. It prints the commit and the links the verifier's delegation needs.
   - **Dependencies** (`[dependencies]`) or **budget** (`[budget]`) red: with `AES_APPROVALS="ends"` it is a failure like any other, and the guard's lines say how to solve it (send the programmer back; no label). Otherwise it is expected until the human puts the label you asked for when opening the PR (step 2); CI restarts by itself. One nobody announced: give the human the figures and the possible split. Recommend the split when the task has two results; the human chooses.
   - **Classify each failed attempt once**, including pre-push failures. Run `python3 .claude/scripts/aes-task.py record <branch> <kind> <attempt-id>` using a stable run ID or SHA plus attempt number. Use the same ID for duplicate reports. Apply this also to verifier FAIL before R2. A nonzero result stops automatic retries. For code defects use R2. For infrastructure, permissions, requirements, method defects and false positives route to the responsible owner. An approval pending on the PR is a wait. See 04 §9.
6. Green → read the assumptions in the programmer's report (one contradicting the note or the DoD is an R2, no verification spent), then `aes-wt.sh delegate task/<ID>/<TASK>` and the **verifier** with **V1**, in the background (**V1r** if it already verified an earlier commit of this branch; its binding also comes from `aes-bind.sh`). Meanwhile, start the next task the graph allows.
   - Always include the local review instruction in V1 or V1r. The verifier collects the one step 5 started, or runs it if there is none for that commit. Do not wait for it before delegating, or send the verifier back after PASS. Include the result in the report. An unresolved critical blocks PASS (R2 or human dismissal for this SHA and ID). Never set `aes.ocrDismissed` yourself.
7. Verifier result:
   - **FAIL** → record the attempt under step 5 and respect the stop decision, then `bash .claude/scripts/aes-verified.sh <n> --fail --report <file>`, then **R2** (a cycle).
   - **PASS with findings** → the profile's rule or 02 §9.3: task defect Medium or higher → R2; task defect Minor → backlog `BUG-NNN`; specification gap → note and catalogue at close; pre-existing → backlog defect. Note each classification as a decision.
   - **PASS** → `bash .claude/scripts/aes-verified.sh <n> --sha <commit the verifier checked> --report <file the verifier left>` publishes the report on the PR and records the result (without it, an approval does not merge a task, 07 §10). It refuses a report without the proof this change asks for: send it back with **V1r**, never complete it yourself. Then, with `AES_APPROVALS="ends"` and `who <n>` saying `flow`, ask nobody: it merges by itself, and you go on with the next task (`aes-ci.sh <n> --merged` in the background). Otherwise **G1**.
7b. **Waiting for CI:** `aes-ci.sh` exits **4** when the PR conflicts with its base. GitHub runs no CI on such a PR ("Checks awaiting conflict resolution"), so it would wait forever (2.9.2). Then `bash .claude/scripts/aes-sync.sh <branch>`: it merges `dev` and keeps both sides' rows in the lists every item appends to (`AES_UNION_RE`: `specs/active-stories.txt`, `docs/harness-findings.md`, `docs/feature-map.md`), commits and pushes. Any other conflicting file is listed with its owner, and the merge is undone.
8. The human (or, with `"ends"`, the flow) **approves** it and it merges by itself with a **merge commit** (with `AES_TRAIN=1` it boards the next train, `references/train.md`: do not bring `dev` into it), so the commit plan reaches `dev` as reviewed (07 §4, §10). After each merge: `aes-graph.mjs <ID>` again; `aes-flow.yml` brings `dev` into every other open PR (its approval holds, since its own changes are the same) and its CI runs again. A PR marked `aes:conflict` is yours to resolve, in its worktree: merge `dev`, resolve, the checks, push. Its verifier PASS still holds if the merge was clean and CI is green; a conflict or a red CI is a re-verification (**V1r**). Nothing else is merged between the last task and the close.

## 4. Close
1. With every task merged: `git pull` on `dev`, `bash ci/validate.sh` and the acceptance tests of `<ID>`.
2. Prepare a concrete **demo** (`bash .claude/scripts/aes-servers.sh start --web` and the addresses it prints; `aes-probe.sh` shows the API); ask the human for `Accepted` or `Rejected`, and for nothing else (a cost they give you unasked goes in `aes-metrics.mjs --claude`). In the same message, **what happened since they approved the contract**: `node .claude/scripts/aes-demo.mjs <ID>` (2.26.0), shortened to what they should know to decide: what was not checked, what was found and how it was classified, the decisions you took, new packages, budgets passed. Do not soften it: with `"ends"` it is the only place they see it. In a **T3**, the sensitive files and the command that shows each diff; the item is not `Accepted` until they say they read them. If `Rejected`, `aes-servers.sh stop`.
3. If `Accepted`: `p=$(aes-wt.sh open spec/<ID>-close)`. **The feature cards first, on servers just started** (03 §6; `aes-servers.sh stop`, `start [--web]`: the demo's data would mislead them). For each feature the verifier drove, write or correct its card in `$p/docs/features/<slug>.md` (`docs/aes/templates/feature-card.md`) from the commands in its report, link it from its row of `$p/docs/feature-map.md`, and try it from the main checkout: `node .claude/scripts/aes-features.mjs drive <slug> --mark --cards "$p"` (`changed`: the recipe is wrong, or the product is; find out which). Then `aes-servers.sh stop`, and, inside `$p` (with `AES_RECORD=lean`, the items marked *(full)* are done only if the item had a FAIL cycle, a BLOCKED, an intervention or CI over the budget):
   - `bash .claude/scripts/aes-note.sh consolidate <ID>` (it writes the item's record, `docs/records/<ID>.md`: its findings and its failures as `FL-<ID>-N`, 2.10.0; one file per item, so two closes never conflict; like `aes-metrics.mjs`, it reads the notes and the runs from the main checkout's `.aes/` wherever it runs, 2.6.3);
   - Always capture local metrics, including lean closes. For lean use `node .claude/scripts/aes-metrics.mjs <ID> --write`. For full use `node .claude/scripts/aes-metrics.mjs <ID> --ci --write --models "<Claude roles and models>" --fail "<cycles per task>" --interventions "<count and kinds>" --blocks "<permissions and classifier; the hooks count their own>"`. Do not break times or costs down by hand: the script's output is the evidence;
   - the D-NN in `.aes/items/<ID>/decisions-pending.md` into the story's "Decisions";
   - `docs/feature-map.md` (03 §6): a row per feature the item delivered or changed, in the user's words, with where it lives and its regression. Inside `$p`, `node .claude/scripts/aes-features.mjs check <ID>` says what a card lacks;
   - each failure in the record with its cause, its pattern and its control, with its layer (09 §2). `node .claude/scripts/aes-lessons.mjs check <ID>` says what is missing, and the pre-push refuses the close without it: a pattern that already happened needs a check, not text. A control you applied or saw working in this item: `aes-note.sh control <FL-ID> applied|verified …`, before `consolidate`. A correction that a rule can make impossible becomes that rule, in a `CH-NNN` if it does not fit this close, **when the rule lives in the project** (its adapter, lint, profile, tests). **When the fix lives in AES itself** (a script, hook, workflow, contract, skill or the standard: what `aes-update.sh` overwrites), it is not a backlog item: write its control as `[aes][<layer>] …` and it appears in `bash .claude/scripts/aes-note.sh proposals`, for the human to take to AES (2.18.1: the backlog is the project's);
   - `docs/design-catalog.md` with what the notes introduced; an ADR proposal for conventions that apply to other stories;
   - **delete the technical plan** (`git rm specs/<ID>/plan.md specs/<ID>/TASK-* specs/<ID>/acceptance-test-plan.md`); the story and the `*.verify` files stay; note in the story's "Close" what you consolidated;
   - *(full)* `docs/retrospectives/<ID>.md` (no metrics table: it is in the record already, 2.11.0): **only** patterns (one control each, **with its layer** like the failures', and its origin: code, specification or harness), the line of `bash .claude/scripts/aes-note.sh stats`, whether the feedback budget held (05 §13; if commands dominated the time, propose a feedback rule for the project). After the close, `bash .claude/scripts/aes-audit.sh due` (2.19.0): if an audit is due, propose it to the human as the next session (`references/audit.md`). If a task's CI went over the budget, `bash .claude/scripts/aes-harness.sh --gaps` says which lessons the project is missing: each one a `CH-NNN`, unless one already covers it (2.8.1); a pattern whose control is AES's is marked `[aes]`, never a `CH-NNN`; and open decisions;
   - deferred defects as `BUG-NNN` rows (Severity, Status `Draft`) with their note (AES's `templates/defect.md`); the item's status in its story (`aes-backlog.mjs set <ID> Accepted`; not in its backlog row, 2.17.0); the empty file `specs/active/<ID>` (it puts the item in regression; 2.10.0, one file per item instead of a shared list).
   - `bash .claude/scripts/aes-record.sh`: if it suggests another mode, tell the human in the close's message (they change it, not you).
   One commit (`docs(<ID>): close`), push, `aes-wt.sh close spec/<ID>-close`.
4. Before pushing the close, run `bash .claude/scripts/aes-sync.sh spec/<ID>-close dev --prepare`, inspect the result and push: another item may have closed while you wrote this one, and a PR born in conflict gets no CI (2.9.2). PR into `dev`. Wait with `aes-ci.sh` (exit 4: `aes-sync.sh` again). Confirm `kind=close` and `item=<ID>`. With `docs_only=true` (the usual close, 2.25.0) CI took seconds and ran no test: say so when you ask for the approval. Otherwise, confirm that the item's tests and verification commands ran and passed. **GATE.** The human approves; `aes-flow.yml` keeps the close branch up to date with `dev` (another item may have closed; FL numbers and backlog rows are the usual conflicts, marked `aes:conflict`).
5. After the merge, wait in the background for CI on `dev`, the first run of the regression with this item in it: `gh run list --workflow aes.yml --branch dev --event push --limit 1` (the run of the close's merge, or a later one), then `gh run watch <run id> --exit-status`. **If it is red, nothing else merges into `dev`** until it is corrected: tell the human at once, and take the automatic merge off the PRs that wait (`gh pr merge <n> --disable-auto`). With `AES_APPROVALS="ends"` the flow does that by itself for what it approved, and goes on when `dev` is green; a PR the human approved still merges, since it may be the fix. Then: `node .claude/scripts/aes-items.mjs release <ID>` and `bash .claude/scripts/aes-note.sh clear <ID>` (only this item's notes), then `git pull`; confirm the board.
6. Give the human the output of `node .claude/scripts/aes-lessons.mjs report` if a lesson waits for a decision: one question, about the first one, with your recommendation. Then evaluate the gate for the next item and tell the human what comes next (batch, release or story) — in a **new session** (`/clear`).

## Templates
Copy them as they are and fill in only what is between `<>`; write them in the project's language, keeping the first line.

**Q1 — QA writes the checks**
> Project language: `<AES_LANG>`. Item `<ID>`. Read `specs/<ID>/<ID>.md` and `specs/<ID>/plan.md` and follow your contract: write the acceptance tests (or verification commands) with their tags, confirm RED with `ci/red-check.mjs` (and `ci/run-verify.sh`), and leave the plan in `specs/<ID>/acceptance-test-plan.md` with each assumption marked visible or internal. A `.verify` runs on every PR from close on: a few seconds, no image or full build.

**Q2 — Returning work to QA**
> Project language: `<AES_LANG>`. Item `<ID>`: your delivery does not meet `<rule>`. Evidence: `<verbatim tool output>`. Fix it following your contract and run the checks again.

**P1 — Implementing a task**
> Project language: `<AES_LANG>`. Task `<ID>/<TASK>`. You work in your own worktree of `task/<ID>/<TASK>`. Read `specs/<ID>/<TASK>.md`, `specs/<ID>/<TASK>.scope` and `specs/<ID>/<TASK>.criteria` if it exists, and follow your contract and the task's commit plan.

**V1 and V1r, required** — Append: "Collect the local second review with `bash .claude/scripts/aes-ocr.sh review` (your contract, step 1): it is usually saved already. Never `sleep` for it. Confirm or refute actionable findings in the same report, and record each one you refute with `bash .claude/scripts/aes-ocr.sh refute` (your contract, step 3), or the next review raises it again. Reuse prior evidence for unchanged IDs only when supplied and still applicable." Include the previous findings and their evidence on V1r. Then: "Leave your report in a file outside the repository, check it with `node .claude/scripts/aes-proof.mjs check <branch> <file>` and end with its path, the result and the findings."

**V1 — Verifying a task**
> Project language: `<AES_LANG>`. Verify the task `<ID>/<TASK>` on the current branch against its specification, following your contract. CI: PR `#<n>`, run `<run link>` on commit `<sha>` (`<steps and result>`); if it is green on that commit, do not re-run validate.sh or the regression (your contract, step 1). Points of attention (facts, not conclusions; optional, 3 at most, plus the second review's High and Medium findings): `<commit or file — what changed>`; `<R-n — severity, file:line, the finding's text>`.

**V1r — Re-verifying after a FAIL cycle**
> Project language: `<AES_LANG>`. Re-verify the task `<ID>/<TASK>` on the current branch, following your contract (re-verification). You already verified `<commit>`; FAIL cycle `<n>` fixed: `<findings, one per line>`. CI result: `<run link>` (`<steps and result>`).

**V2 — Verifying after the fact** (something was merged without verification; note it as an incident)
> Project language: `<AES_LANG>`. After-the-fact verification of `<ID>/<TASK>`, already merged into `<dev or main>` (`<hash>`) without verification. Verify that branch against the task's specification, following your contract. Facts: `<what CI ran and what it did not>`.

**R1 — Correction after human review**
> Project language: `<AES_LANG>`. Correction in `<ID>` requested by the human: `<change, in one sentence>`. Reason: `<rule or criterion>`. Make only that change, following your contract, and update the plan if appropriate.

**R2 — Correction after a FAIL**
> Project language: `<AES_LANG>`. Task `<ID>/<TASK>`, FAIL cycle `<n>` of 3. Failure: `<verbatim check output or verifier finding: criterion, reproduction>`. Fix it following your contract, without leaving the surface. If the fix requires leaving it, report BLOCKED.

**G1 — To the human, after a PASS**
> `<ID>/<TASK>`: verifier PASS, report published on PR #`<n>`. **Evidence** of each criterion: the PR's comment "AES · evidence of the criteria" (traces with screenshots of every step). Diff coverage: `<reviewed>/<total>`. Findings and their classification (02 §9.3): `<F-n — origin, type, severity → cycle / backlog / note>` or "none". **Not checked:** `<what the report leaves out, and why>` or "nothing". If you agree, merge it with a **merge commit** (it keeps the reviewed commits); do not merge with CI red.

## If something does not fit
If the harness does not allow doing something as written, do it in the closest possible way, note it as a finding and tell the human. Never a silent shortcut.

### Mandatory risk and property review
At design, record approved behavior, applicable domains, invariants, generators,
independent oracle and a counterexample in the existing technical plan. Include
conservation and rounding, persistence, cancellation, retries and ordering where
applicable. Escalate undefined behavior to the owner. Never infer the oracle from
production code. For state changes compare sequences with a simpler reference model.
At design and after staging all task changes, the orchestrator runs
`python3 .claude/scripts/aes-risk.py <base-ref> "<approved behavior>"` from the
task root. Pass each earlier or architect-identified domain via repeated
`--raise-risk money|state|boundary|validation`. Keep the higher policy and
union of signals. Recheck added scope before closing. Missing evidence blocks
closure. For code without a meaningful property record why and obtain verifier
agreement. For a boundary candidate the architect identifies an isolated local
data transformation and synthetic inputs or records why inapplicable. The
verifier confirms the decision. A candidate alone never launches a campaign.
QA separates new behavior and defect reproducers (existing RED tool, expected
reason mandatory) from preserved invariants (separate native test suite, may
already pass). Never count baseline green as RED or skip a criterion. Investigate
unexpected failures separately. Run both suites green on final code, persist
minimal counterexamples and record the replay command. Verifier checks both
reports, risk changes and independent expected results.

### Independent challenge (mandatory when adversarial is true)
Before QA finalizes RED follow the installed aes-cycle
`references/adversarial-tester.md`: write the approved behaviour in a file and run
`bash .claude/scripts/aes-adversarial.sh run <ID> <behaviour.md>` in the background. It makes the three
passes in order, records their cost and merges them in `.aes/items/<ID>/adversarial/cases.json`.
Never stop early based on coverage. To add QA, OCR and verifier reports in the same format:
`python3 .claude/scripts/aes-cases.py --item <ID> --cycle design.json review.json challenge.json qa.json`.
Missing, malformed or conflicting evidence blocks handoff. Preserve the originals
and document any resolution against the approved behavior. QA integrates validated
cases. Record provider, model, effort, duration and replay evidence. Reuse results
only for unchanged behavior, contract and relevant diff. The verifier checks the
three reports and replays confirmed regressions before closure.

For a confirmed adversarial defect using command verification, QA must use
`<case>.adversarial.verify`. Put `# aes: expected-red <case-id>` in lines 1–5.
After checking the actual observed value, a trusted adapter must emit exactly
`AES_ASSERT_FAIL <case-id>` and exit 1 for that specific mismatch, or emit
`AES_ASSERT_PASS <case-id>` and exit 0 on success. Infrastructure errors exit 2.
Do not echo model output as evidence. Do not run model-supplied replay strings.
Reject unresolved oracle conflicts. Keep preserved properties outside RED.

### Sequence and mutation checks after GREEN
For changed rules with persistent state, retries or interacting operations,
QA specifies commands, preconditions and observable invariants. The programmer
uses the stack's property framework to generate valid sequences and compares
each step to an independent model (for example, a journal instead of a balance
counter). Include repeated and distinct identities with equal payloads. Record
the seed and preserve minimized failures as ordinary regression tests.

For changed business decisions or state transitions, the verifier runs the
focused suite on a clean baseline, then challenges each changed invariant with
a plausible single behavioral change in a disposable copy. Use the profile's
runner (`aes-mutate.py`), the stack's mutation tool or a reviewed local fixture. Never mutate the working tree or
accept arbitrary commands from proposals. Reuse dependencies, isolate outputs
and rerun the clean control. Only a relevant assertion failure counts as caught.
A survivor requires a stronger test or recorded proof of equivalent behavior.
Build errors, timeouts, stale binaries and zero matching tests are inconclusive
and must be resolved before claiming success. Record target, baseline revision,
seed, result and replay command. Reuse evidence only for identical inputs.
This is a focused check at closure, never a full campaign on each push.

### P3 local robustness campaigns
The architect names the changed pure parser, decoder or serializer, its round-trip
or domain invariant, synthetic seeds and reviewed libFuzzer executable in the plan.
The verifier checks applicability even when automated classification missed it.
For unrelated changes record why no target applies. For an applicable change run
`python3 .claude/scripts/aes-fuzz.py task <binary> <seed-directory>` after GREEN,
then use `closure` on the integrated revision before closure. Use `scheduled`
for separate maintenance runs only. The budgets are 15, 60 and 600 seconds.
Do not repeat unchanged campaigns on push. Key evidence by source revision,
target digest, seed set and phase. Rebuild the target after source changes.
Use trusted local CPU-only adapters, never network clients, production data or
generated shell commands. Linux user systemd limits the campaign to 80% of
one core, 1 GiB and 32 tasks. One campaign per user runs across checkouts.
Keep build work under existing project controls. The runner shares only
successful corpus entries between worktrees in the same Git repository.
Exit 75 defers under pressure. Missing isolation or instrumentation, timeouts
and resource failures block evidence. Do not count them as product defects.
Replay a saved failure on the exact target, reduce to a minimal example and
add a regression before closing. A passing campaign proves only the tested
invariant for the explored inputs. Never use it to skip independent review.
