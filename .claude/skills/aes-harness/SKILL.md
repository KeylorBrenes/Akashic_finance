---
name: aes-harness
description: How the AES orchestrator tunes a project's harness from day one (standard/05 §13) — fast CI, local checks that catch what CI would, tests that do not flake, parallel work without collisions — with the lessons of earlier AES projects as a checklist. Use it at inception, before EN-001's design notes, and as an audit of an existing project (after an AES upgrade, or when a retrospective finds the feedback budget exceeded or the same kind of failure twice).
---

# Tuning the harness (AES 05 §13)

Every item below was a real cost in an earlier AES project (mostly aes-todo: Rust + React + Playwright). Each one was found late, cost a FAIL cycle, a stuck PR or minutes on every CI run, and was fixed with a chore. This skill applies them **before the first item**, so a new project starts where aes-todo ended. The checklist is general; how each item is done depends on the stack: use the `aes-stack` recipes (`references/ecosystems.md`) for the commands.

## When it runs (2.8.1)

Nobody has to remember it. `.claude/scripts/aes-harness.sh` checks the 12 items a program can check, and it runs on its own:
- **at inception**: `aes-inception` step 9 calls this skill;
- **on every AES upgrade**: `aes-update.sh` runs the new version's checks, and each gap is a point for a person in the update PR;
- **before every release**: each gap becomes a `CH-NNN` for the next release (`aes-cycle`, release);
- **at an item's close, when a task's CI went over the budget**: the close names the gaps.

Run it by hand any time with `bash .claude/scripts/aes-harness.sh`. It prints one line per item: `ok`, `gap`, `n/a`, or `?` (could not measure). The full audit (below) is for the six items that need judgement (6, 9, 11, 12, 16, 17), and for turning gaps into chores.

## Two modes

- **Inception** (`aes-inception` steps 9–11): go through the checklist with the chosen stack. Each item ends as one of these: a rule in the profile's "Feedback speed" section; a piece of EN-001's design notes (CI, fixture, adapter, test helpers); or "does not apply", with the reason. EN-001's CI proves the rules on day one.
- **Audit** (an existing project): start from `bash .claude/scripts/aes-harness.sh`; for the items it cannot check, check them with the command given, and write down the result: `ok`, `gap` or `n/a`. Each gap becomes a chore in the backlog (`CH-NNN`, "For …, we need …"), ordered by what it costs today (minutes per CI run, FAIL cycles, stuck PRs). Show the human the table in one message, with the measurements, before adding the chores. Gaps that touch the same files go in one chore.

## The checklist

### A. CI under the budget (a task's CI under 5 minutes)

1. **Measure before guessing.** Take the step times of the last task's run, for example `gh api repos/<o>/<r>/actions/runs/<id>/jobs --jq '.jobs[].steps[] | [.name, ((.completed_at|fromdate)-(.started_at|fromdate))] | @tsv'`. Any step over a third of the budget gets a rule. *aes-todo BUG-008: acceptance took 174 s of 329 s.*
2. **Build once, cache by the lockfile.** CI compiles once (a build cache keyed by the lockfile: `Swatinem/rust-cache`, `actions/setup-node` with `cache`, NuGet, Gradle). Later steps reuse that build. *aes-todo CH-001: `cargo run` per test, 240 s per suite.*
3. **The acceptance fixture starts the build that already exists.** It builds the server and the web once per run, then starts the binary in each test. It never uses `cargo run`, `dotnet run` or `npm run dev`.
4. **Acceptance in parallel from the first test.** Tests are isolated in their data (05 §2.5), so they run with several workers (`fullyParallel: true`; in CI, the runner's cores). Each worker gets a server on a port of its own: the port from `AES_PORT_<default>` (the servers lock, 2.7.1) plus the worker's index. No port is a literal in the tests or the config. *aes-todo: one worker because of the fixed port 5080; CH-015.*
5. **Browsers and tools cached.** Playwright's browsers are cached, keyed by Playwright's version, and so are Semgrep and cargo-audit when the action installs them. That saves around 20 s per run.
6. **A heavy `.verify` does not repeat the suite.** A verification command that runs tests in a loop (a flaky-test check) runs only the module it is about.

### B. What CI would catch, caught on the role's machine

7. **A rule about the code goes in the linter.** Every convention that can be checked by a program goes into the adapter's `stack_validate`, so `bash ci/validate.sh` fails locally. That includes the width of comments (`bash ci/aes-comment-width.sh <max> <paths>`, since formatters do not wrap them), forbidden imports between layers, and a banned API. A `.verify` for such a rule only runs in CI. *aes-todo FL-023: a 103-column comment, a FAIL cycle.* Go through the "Conventions the linter does not catch" in `CLAUDE.md` and `.opencodereview/rule.json`: each one that a program can check moves to the linter, and leaves the list.
8. **Formatter and linter settings committed**, with the project's width (`rustfmt.toml`, `.prettierrc`, `.editorconfig`), so every role and CI format the same way.
9. **Every tool every role needs is installed for every binding.** `aes-doctor.sh` covers the toolchain, Playwright, Semgrep and cargo-audit. A role in OpenCode has the same permissions to run them (`opencode.json`). *aes-todo FL-012: Semgrep was denied to the OpenCode programmer.*

### C. Tests that do not flake

10. **Time is an input** (05 §2.7). Logic that depends on time receives the clock or "now" as a parameter. In the browser, tests use Playwright's `page.clock` (`pauseAt` or `setFixedTime` stop it; `install` does not). Say how in each design note. *aes-todo BUG-008 and US-025.*
11. **Data isolation.** Each test creates its own data and finds it by a marker of its own. No global counts, and no assertion on how many migrations exist. *aes-todo FL-006: a health test asserted exactly one migration, and the next migration broke it.*
12. **Shared helpers per suite from the first test.** One module per suite (`tests/acceptance/fixtures/`, `tests/common/`) holds the login, the creation of data and the API client. The guard rejects a repeated helper; starting with the module avoids the rework. *aes-todo CH-009.*
13. **A short wait in RED.** The acceptance config reads `AES_EXPECT_TIMEOUT` (CI passes 3000 ms during RED), so a failing test fails in seconds, not at the full timeout.

### D. Several items at once without collisions

14. **Shared files split by screen or module from the start.** Translations, styles and route tables are one file per screen, with a small index that imports them. *aes-todo CH-016: every story touched `es.ts` and `styles.css`, and every pair of parallel PRs conflicted there.*
15. **Migrations with a timestamp version**, never the next number by hand.
16. **One build directory per role is the default, a shared one is a choice.** For compiled languages, decide whether worktrees share a build cache (`CARGO_TARGET_DIR`, the NuGet cache). Write the decision in the profile.

### E. The platform, before the first PR

17. **The flow is set up.** Run `bash .claude/scripts/aes-flow-setup.sh` and `bash .claude/scripts/aes-doctor.sh`. The agents' app has "Commit statuses: Read and write", `aes/verifier` is a required check, and auto-merge is on. *aes-todo FL-022: a 403 kept every task from merging.*
18. **The profile has "Feedback speed" before the first item**, with the budget and this checklist's rules. *aes-todo FL-010: the cycle started without it.*

## What it leaves

- **At inception:** the profile's "Feedback speed" section, with one line per item (the rule or "n/a: reason"). EN-001's design notes cite the item numbers they build. EN-001's close records the first CI's step times as the baseline.
- **In an audit:** the table (item, `ok`/`gap`/`n/a`, measurement), the chores, and a line in `docs/harness-findings.md`.

A lesson from a new project that is not on this list and applies to any stack is proposed to AES, the same way as an ecosystem AES does not know (`aes-stack`).
