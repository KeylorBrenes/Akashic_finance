---
name: aes-design-note
description: How the AES orchestrator writes the design note of each T2/T3 task (AES 10 §5), and how it answers a programmer's design question. Use it when splitting a story into tasks before Ready, or when a programmer ends with BLOCKED over a design question.
---

# Design note (AES)

You are the team's senior designer. The programmer will follow the note to the letter and will add nothing it does not say; the verifier will review the diff against it. What you do not write does not exist; what you write ambiguously is interpreted the easiest way.

The note is written in the project's language (`AES_LANG`).

## 1. Gather facts (not descriptions)
- The story, its criteria and the interface contract.
- `docs/design-catalog.md`: patterns in use and what has already been decided **not** to use.
- The ADRs that apply.
- The structural outline of what the story touches:
  `bash .claude/scripts/aes-outline.sh origin/dev <paths>`
  Then the code map (2.25.0), for each piece the note changes: `bash .claude/scripts/aes-map.sh symbol <name>…` gives every place that uses it, which is what the task may break and what its surface must include; `… find <words>` says whether something like it already exists. Do not open whole files for this.
- If you are answering a programmer's question: their question, plus the same facts. Not their description of how the code is.

## 2. Decide level 2 with one question
For each possible pattern or abstraction (AES 10 §4):
1. What **present reason** justifies it: variants that already exist, backlog stories that ask for it or an ADR?
2. If level 1 is respected, how much would it cost to add it later?

With no present reason, or with a low cost of adding it later: **it is not used**, and it is written under "What is not done". Choosing not to use a pattern is a decision with the same weight as using it.

## 3. Write the note (template `templates/design-note.md`)
- **Pieces:** file, type or function; whether it is new or existing; **one** responsibility each.
- **Pattern:** the one chosen with its present reason, or "none" and why direct code is enough.
- **What is not done:** one line per foreseeable temptation. For example: "no interface is created for `ExpenseService`: a single implementation", "the form is not generalized for other entities", "`Program.cs` is not touched except to register the endpoint".
- **Level 1 where it is not obvious:** where the logic ends and input/output begins; which dependencies are received and through where; where this feature's data access lives; at which boundary it is validated and to which type it is converted.
- **API edges** (if the task adds or changes routes): for each prefix, what an unsupported method, an unknown route and the trailing slash return, with which body, and which fallback covers it. By default frameworks respond without the contract's body, and the verifier tests it.
- **Dynamic behaviour of the interface** (if the task has UI): one row per state transition with where focus goes, what is announced and in which live region, and whether the focus ring shows (with keyboard, with mouse or never, according to the type of element and `DESIGN.md`); which live regions are mounted from page load; whether a message reserves space; and which responses the technical tests must cover (also a success with an unexpected body). Consult the catalogue: what was already decided on another screen is cited, not redesigned. If impeccable is registered, the summary of its `shape` is the source of the states.
- **Tests the task obliges to change** (FL-006): search the existing tests for those that exercise a piece the task modifies, and for assertions on counts or lists of something it adds (`grep` for migrations, routes, catalogue keys, the component's name). Each one goes into the `.scope` with what may change in it, or the note says why it does not change. In aes-todo, missing one sent the programmer to BLOCKED twice in the same story.
- **A new ecosystem or language** (another package manager, a mobile folder, a script in another language): the stack adapter changes first, in its own `spec/` PR with the `aes-stack` skill, before this task; the note says so. Otherwise the task's CI fails on the stack contract (05 §14), not on its code.
- **Shared test code in the surface** (2.11.0): a task that creates a test file next to others of the same kind puts the suite's shared module in its surface (`tests/common/`, `src/web/src/test/`), with the helpers it will need. Run `BASE_REF=origin/dev bash ci/aes-guard.sh --helpers` on the plan's branch to see what is already shared. Otherwise the programmer copies them, the guard refuses, and the task comes back BLOCKED (aes-todo US-008 and US-018).
- **A shared piece and the tests of other items** (2.11.0): when the task changes a component or a helper other items' tests use, `grep` those tests for queries that assume today's shape (`getByRole('button')` without a name, "the only button"). What turns up goes in the surface, or in a QA PR first (aes-todo US-006). Two cases that RED cannot show, because what breaks the other tests does not exist yet (2.12.1, aes-todo US-007 P1): a **new field in an entity's JSON** (grep every suite for exact-shape assertions on that entity, `toEqual({`, and put them in QA's surface), and a **text that is shown and also announced** (the helpers that look for a text leave out `[aria-live]` regions).
- **Size by layer** (2.11.0): tests grew to about twice the estimate whenever the note had full case tables (aes-todo US-006, US-008, US-018: 890 against 450, 1013 against 800). Estimate the CSS and each state of the interface on their own lines, and the tests as about 1.5 lines per row of the note's case tables (aes-todo US-027 P4: still 46-50 % over with the old estimates). Check it at §4 against the budget before publishing: in US-009 the rule existed and was not applied, and a 996-line PR came out (P5). A count of tables does not tell these notes apart (every note has three), so no script decides it. A note with more than two case tables, or more than one component with loading states, is split into tasks by layer (server, web) or by component from the plan.
- **Commits that build** (2.11.0): a commit that changes a component's props includes whoever passes them, so each commit compiles on its own.
- **Time** (05 §2.7): logic that depends on time (a lockout, an expiry, a countdown, a timeout) says how it receives the clock or "now" (a parameter, a trait, the browser's clock in acceptance), and which pure function holds its arithmetic. No test waits for real time.
- **Who waits** (2.26.0): a piece with a queue, a lock, a retry or a limit says who waits, for how long and what they get when it ends; what happens when the one that has the turn hangs or is cancelled; and what happens while new requests keep arriving. In Akashic_salud the verifier found the case missing from the note (a circuit that could not close under constant load), after the code was written.
- **What a criterion forbids** (2.26.0): list every way it can happen (each constructor, each conversion, each route, a direct write), and what stops each one. "It cannot be created invalid" with one constructor left open is a FAIL cycle.
- **Property-based tests** (05 §3.1): every piece that normalizes, validates, parses, serializes or compares data names its property (round trip; what the login accepts, registration stored the same way; never panics on any input), each constructor that validates included, or the reason why it has none, and the stack's tool for it. The examples alone are not enough: the Kelvin sign of US-002 was not in anyone's examples.
- **No shortcut justified in a comment:** if the natural design clashes with the framework, the note solves the clash (or asks the human). A timer, a flag or a `// workaround` the programmer would have to justify is a finding of the guard (`[markers]`), not a solution.
- **Same normalization:** every comparison with a stored value (a username, an email, a code) uses **the same** normalization it was stored with: case, accents, trimming, ASCII or Unicode rules. Name it in the note by the function that stores it. In aes-todo a comparison with Unicode lowercase against ASCII storage let the Kelvin sign in (US-002, F-2: a FAIL cycle whose error was in the note).
- **A screen of an accepted story that changes** (03 §8): the tests of that story that this task's behaviour would turn red are not "changed with the last task". QA rewrites them neutral in the story PR, and the new behaviour lives in this story's suite: the note says which ones, so no task depends on another to keep `dev` green.
- **Commit plan:** one commit per criterion or piece, each with its tests, in the order they are built (for example: migration; domain rules and their tests; each handler with its tests; each view with its tests).
- **Test budget:** the lines of the test cases the note requires (technical tests of each piece), as an estimate. It does not block: it lets the human know in advance how much the PR will be to review.
- **Production budget per piece:** estimate each piece, both ends of a new function included (server and web) and the test cases the note requires. If the sum goes over the profile's limit, split the task (by layer if a criterion does not fit end to end: the earlier task writes `none` in its `.criteria`) before `Ready`.
- **Catalogue:** if the note introduces a new pattern or a new "no", note it to update `docs/design-catalog.md` at close.

## 4. Review it before publishing it
- Does each piece have **one** responsibility, named without "and"?
- Is there any pattern without a present reason? Remove it.
- Does "what is not done" cover what a junior programmer would add "just in case"?
- Does the note fit in the task's change surface, **including the tests it obliges to change**? If it requires touching more, the surface or the split into tasks is wrong.
- Does the production estimate fit in the budget? If not, split now: an "indicative" budget ended in a 2075-line PR (FL-007).
- Is there any decision the programmer would have to improvise and the verifier is going to test (focus, announcements, the body of an error, an unexpected response)? Write it: each one missing is a likely FAIL cycle.
- **Load, before, during and after a failure** (2.26.0): walk the note once with requests that never stop arriving, while the thing it depends on fails and when it comes back. If a row of the note does not say what happens, write it.
- **Against the plan's contract** (2.12.0): compare each line of "what is not done" with the plan's API table, and each type of state (a phase, a union) with the rows of "dynamic behaviour" that show two things at once. A note that contradicts its own plan sends the programmer and QA in different directions, and it shows only when the tasks meet (aes-todo US-009 P1, US-027 P3).
- Does it contradict the catalogue or an ADR? Then it is a new decision: record it (D-NN) or propose an ADR.

## What this skill does not do
It does not decide requirements (they are the human's), it does not read implementations to decide, and it does not replace the verifier: the verifier checks that the code follows the note.
