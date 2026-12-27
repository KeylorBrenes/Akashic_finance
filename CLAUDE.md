# Akashic Finanzas — project instructions

Project managed with **AES 2.26.0** (https://github.com/KeylorBrenes/AES---Agent-Method).

## At the start of each session
- **If `docs/backlog.md` does not exist, the project has no planning yet:** before anything else, use the `aes-inception` skill and ask the human for the idea (in blocks of concrete questions). Do not write code or create stories without it.
- If it exists, continue with what the human asks; to advance a backlog item, the `aes-cycle` skill.
- Project language: `AES_LANG` in `.claude/aes.env`. Everything you and the roles write (stories, plans, reports, backlog, messages to the human) is in that language.

## Branches
- `main`: what is released. `dev`: what is integrated and the base of all work. Only releases (`dev → main`) and defect hotfixes (`BUG-NNN`) reach `main`, and after each one a back-merge `main → dev` is done (merge commit).
- The main checkout stays on `dev`; each role works in its own worktree (`.claude/scripts/aes-wt.sh`). The orchestrator never `cd`s into a worktree: `aes-wt.sh run <branch> -- <cmd>` or `git -C` (a hook blocks it).

## Roles
- The **main session** is the AES orchestrator, on the most capable model available (it is the senior designer): to advance a backlog item, use the `aes-cycle` skill. One item per session.
- The `qa`, `programmer`, `mechanic`, `verifier` and `auditor` roles follow their own contract in `.claude/agents/`. They run as Claude Code subagents, in OpenCode or in Codex CLI, according to `AES_BIND_*` in `.claude/aes.env` (the OpenCode ones are delegated with `.claude/scripts/aes-oc.sh`, the Codex ones with `.claude/scripts/aes-codex.sh`).
- **Codex can be the orchestrator too** (2.21.0): it reads `AGENTS.md`, which sends it here, and the skills in `.agents/skills/` (the same as `.claude/skills/`); the same hooks guard it, and it delegates the roles bound to Claude with `.claude/scripts/aes-claude.sh`.
- AES core skills in `.claude/skills/`: `aes-inception` (orchestrator, when starting the project or on an idea that does not fit in the backlog), `aes-cycle` (orchestrator), `aes-design-note`, `aes-stack` and `aes-harness` (orchestrator), `aes-dependencies` (orchestrator and programmer), `aes-debugging` and `aes-security-review` (programmer). Third-party ones are installed at user level (`~/.claude/skills`, and `~/.agents/skills` for Codex), not in the repository, and `docs/aes/skills.lock` pins their version (`bash .claude/scripts/aes-skills.sh check`); if impeccable is there, the interface follows `DESIGN.md`, and changing the visual direction is the human's decision. No third-party workflow skill (plans, execution, closing branches) is installed alongside them.
- Hooks in `.claude/hooks/` restrict what each role writes. If one blocks you, do not get around it or ask another agent: report BLOCKED for the human.

## Structure
- `crates/`: the Cargo workspace (server: `finanzas-*`; desktop client: `akashic-ui`, `akashic-desktop`, `finanzas-ui`; UI driver). `migrations/`: SQLx, timestamp versions. Unit and integration tests inside each crate (programmer).
- `docs/design/` and `DESIGN.md`: the approved visual system (tokens rule values). `context/` is local only (brief, prototype, assets): never committed.
- `tests/acceptance/`: acceptance tests (**QA only**).
- `specs/<ID>/<ID>.md`: the story, in the customer's language; it is kept. `specs/<ID>/plan.md`, `TASK-*`, `acceptance-test-plan.md`: the technical plan, deleted at close. `*.verify`: verification commands, kept (**orchestrator, QA and human**).
- `docs/backlog.md`: the single source of the backlog. An item's status lives in its story (`specs/<ID>/<ID>.md`) from Ready on, and only `Released` goes back in its row (`node .claude/scripts/aes-backlog.mjs set|status|sync`, 2.17.0); the board `.aes/board.html` is generated from it, by itself, after each `git pull` (local hook; by hand: `node .claude/scripts/aes-board.mjs`).
- `docs/`: brief, architecture, ADRs, design catalogue, profile, backlog (with defect severity), feature map (`docs/feature-map.md`), findings, `docs/aes/` (DoR/DoD).

## The approved design lives in `context/` (local, never committed)
- `context/akashic-design-system/` is the **complete design the owner already made and approved**: the prototype `Akashic.html`, every screen in both themes (`pantallas/`), components, tokens, fonts, icons, illustrations, ornaments, textures, and the mascot **Aki** (`mascota/`, `context/aki-catalogo-estados.md`). The brief is `context/akashic-finanzas-brief.md`. `docs/design/` holds only text copies of it.
- It is the source for every interface story: build what it shows; do not redesign or invent screens, states or Aki's expressions. Changing the visual direction is the owner's decision.
- It is gitignored (~100 MB), so **a fresh clone (another machine, Linux) does not have it**: before any interface work, check that `context/akashic-design-system/` exists; if it does not, stop and ask the owner to copy the folder in.
- Role worktrees do not contain it either. For each interface task the orchestrator copies the screen's reference captures into `specs/<ID>/` (and the assets the story uses into `crates/akashic-ui/assets/`, with `Licencias.txt`), or gives the role the absolute path to read; the verifier compares the result with the matching approved screen.

## Delegating to the roles in Codex (EN-001)
Every P1 to a Codex role says, besides the template: the guard's `FAIL [dependencies]` for dependencies the task authorizes is expected (check the rest with `AES_ALLOW_DEPS=1`); reading the user-level impeccable skill (`~/.agents/skills/impeccable`) is allowed; the visual check with computer use is the verifier's; a note never sends a role to a script its hook forbids (`aes-probe.sh`, `aes-servers.sh`).

## Risk-based tests (AES 2.26.0)
Besides the acceptance and technical tests, an item that changes code gets the checks its risk asks for. The details are in the `aes-cycle` skill; tell the owner which ones ran and which do not apply, and why.
- **Risk:** `python3 .claude/scripts/aes-risk.py <base> "<approved behaviour>"` at design and again on the final diff. It says which of the ones below are needed.
- **Adversarial, before RED:** three independent sessions without tools (design, review, challenge) propose cases, `aes-cases.py --cycle` merges them and QA integrates the valid ones. The model is `AES_BIND_ADVERSARIAL`'s (`references/adversarial-tester.md`).
- **Sequences and mutation, after GREEN:** for rules with state or business decisions. The programmer generates sequences against a simple model (`proptest`); the verifier breaks each changed rule in a disposable copy and a test must catch it.
- **Fuzzing (P3):** only for our own parsers, decoders or serializers: `aes-fuzz.py task|closure`. The bank email parsers (US-013, US-014) are the first candidates.

## Commands
- Validations: `bash ci/validate.sh` (the stack adapter `ci/stack.sh`; its contract: `bash ci/stack-check.sh --tools`. A new ecosystem or language changes the adapter first, in a spec/ PR: the `aes-stack` skill)
- Dependency audit: `bash ci/audit.sh` (one audit per declared ecosystem; it blocks a PR only if the PR changes dependencies; a T0 `chore/` PR fixes it, AES 04 §10)
- Acceptance of an item: `bash .claude/scripts/aes-lock.sh servers -- npm --prefix tests/acceptance test -- --grep "@US-001(?![\w-])"` (the lock gives each run its own ports, `AES_PORT_<default>`: several can run at once)
- A PR's CI: `bash .claude/scripts/aes-ci.sh <n>` (it waits and says green or red; it leaves out `aes/verifier`, the verifier's own result. Not `gh pr checks --watch`, which waits for it forever). `--merged` keeps waiting until it merges (in the background after asking for an approval). Exit 4: the PR conflicts, and GitHub runs no CI on it: `bash .claude/scripts/aes-sync.sh <branch>` (it keeps both sides' rows in the lists every item appends to; the rest goes to its owner)
- The audit of the whole product (before each release, or every `AES_AUDIT_EVERY` items: security, architecture and catalogue, duplication, performance, dead code): `bash .claude/scripts/aes-audit.sh run <name>`, then the auditor (aes-cycle `references/audit.md`)
- The harness checklist (CI speed, local checks, flaky tests, collisions): `bash .claude/scripts/aes-harness.sh` (it also runs on each upgrade, release and over-budget close; the `aes-harness` skill for the rest)
- The integration train (`AES_TRAIN=1`: approved PRs that overlap board, and merge into `dev` together with one CI; the flow builds it by itself): `bash .claude/scripts/aes-train.sh status|drop <N>`, and by hand `build|continue|land` (aes-cycle `references/train.md`)
- An item's tasks together before the last PR: `bash .claude/scripts/aes-integrate.sh <ID>` · each commit builds on its own: `bash ci/aes-each-commit.sh [--now]`
- **Find code with the map before you open or search files** (2.25.0): `bash .claude/scripts/aes-map.sh find <words>` · `… file <path>…` (what it declares, with its lines: read only those) · `… symbol <name>` (where it is and everything that uses it). For the design note too. `git grep` is for literal text
- After changing a contract, a skill, a hook or this file: `node .claude/scripts/aes-agree.mjs` (every command they ask for passes the hooks of the role that reads it, 2.26.0; the pre-push runs it too)
- Task graph: `node .claude/scripts/aes-graph.mjs <ID>` · review checklist: `bash .claude/scripts/aes-ocr.sh rules|plan …`
- Guard: `BASE_REF=origin/dev TASK_SCOPE_FILE=specs/<ID>/<TASK>.scope bash ci/aes-guard.sh --preflight` (a missing human label prints `PENDING` and blocks no role; CI, without `--preflight`, fails until the label is there) (an integration group: several `.scope` separated by spaces)
- Security scan (the project's fixed Semgrep): `bash .claude/scripts/aes-semgrep.sh scan`
- Stabilization gate: `BASE=origin/dev bash ci/defect-gate.sh start <ID>`
- Manual tests and the demo: `bash .claude/scripts/aes-servers.sh start [--web]` · `bash .claude/scripts/aes-probe.sh [--as <user>] <METHOD> <path> [--json …]` · `bash .claude/scripts/aes-probe.sh ui goto … fill … click … expect … shot …` · `bash .claude/scripts/aes-servers.sh stop` (the verifier's and the orchestrator's; one short command per check)
- Who approves the PRs (`AES_APPROVALS`: all, or ends: the human only an item's contract and its close): `bash .claude/scripts/aes-approvals.sh` (the human changes it with `… ends|all`) · who approves one: `bash ci/aes-flow.sh who <n>` · what happened between the contract and the demo: `node .claude/scripts/aes-demo.mjs <ID>`
- How much the cycle records (`AES_RECORD`: full or lean): `bash .claude/scripts/aes-record.sh` (the human changes it with `… lean|full`: a T0 in one go, no agent)
- What the failures teach, and the decision that waits for the human: `node .claude/scripts/aes-lessons.mjs report` · how to try a feature: its card in `docs/features/` (`node .claude/scripts/aes-features.mjs for <branch>|drive <slug>|stale`) · the project's own procedures: `node .claude/scripts/aes-learn.mjs list` · before and after: `python3 .claude/scripts/aes-measure.py --help`
- Observed failures and their controls: `bash .claude/scripts/aes-note.sh stats` · what to take to AES itself (never to the backlog): `bash .claude/scripts/aes-note.sh proposals` · track record for earned autonomy: `node .claude/scripts/aes-trust.mjs`
- Update AES: `bash .claude/scripts/aes-update.sh` (`--check` first to see what it would do; it opens a T0 PR, it does not touch this checkout)

## Protected paths
`tests/acceptance/`, `specs/`, `ci/`, `.github/`, `.claude/`, `.opencode/`, `.codex/`, `.agents/`, `.opencodereview/`, `docs/ci/`, `opencode.json`, `AGENTS.md`, `CLAUDE.md`.

## Conventions the linter does not catch
- Money: `rust_decimal` / `NUMERIC`, never floats; an amount always carries its currency (CRC or USD). API: Problem Details errors, amounts as decimal strings, ISO 8601 dates.
- Accounts keep only the last 4 digits. The MCP (REL-002) never reaches entities or accounts.
- Comments and identifiers in English; user-facing text in Spanish (Costa Rica).
- A stored value is compared with the same normalization it was stored with (case, accents, ASCII or Unicode rules).
- New migrations take a timestamp version (never the next number by hand).
- Commits: `struct:` (no behaviour change) or `feat:` / `fix:` / `test:` / `docs:` / `chore:`. Never mixed.
- Atomic, vertical stories, with the title "As a… I want… so that…"; no provisional code and no "refactor later".
- Acceptance tests: the item's and the criterion's tag (`{ tag: ['@US-001', '@US-001-AC-03'] }`) and the criterion ID at the start of the title.
- An item's workflow changes (`.github/workflows/`) go in a single `spec/<ID>-ci` PR, checked against every compose command of the workflow: the GitHub app has no workflows permission, so the owner pushes only that one (US-001 retrospective; a project decision, not an AES rule).
- Container images never come from Docker Hub: it refuses anonymous pulls at random (`authentication required`, `429 Too Many Requests`). An official image comes from its public ECR mirror with the same tag (`public.ecr.aws/docker/library/postgres:17-alpine`); any other from its own registry (`ghcr.io/…`, `public.ecr.aws/<org>/…`), buildx's BuildKit included (`public.ecr.aws/vend/moby/buildkit:buildx-stable-1`). It covers every place that pulls one: `Dockerfile` `FROM`, `compose.yaml`, each `docker run`/`docker create` in a test helper or in `tests/acceptance/support/`, and the workflows' actions. Before using an image or a tag, check it exists there: `docker manifest inspect <image>` (CH-013). CI pulls each one, signed in, from its own copy in `ghcr.io`: a new or changed image also goes in `ci/ci-images.txt` (`CH-019-AC-04.verify` checks it), and the `ci-images` workflow refreshes the copies every week (CH-019).

## Observed failures
[One entry per real mistake worth recording (AES 09).]
- 2026-12-16, CH-013: the CI pulled `postgres:17-alpine`, `rust`, `debian` and buildx's `moby/buildkit` from Docker Hub with no login. Docker Hub answered `authentication required` and `429`, and `listo_con_base` and `aes-image` went red in PRs that did not touch them (#54, #55, #56); a rerun failed the same way. Control: the container-image convention above.
