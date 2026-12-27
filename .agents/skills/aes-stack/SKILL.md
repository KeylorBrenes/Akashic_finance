---
name: aes-stack
description: How the AES orchestrator writes and changes the project's stack adapter (ci/stack.sh, .github/actions/aes-stack, ci/stack.exempt) so CI covers any language or framework and fails closed. Use it at inception (EN-001), when CI or aes-doctor reports a stack contract failure, and before any item that brings a new ecosystem or language (a new package manager, a mobile app, a script in another language).
---

# The stack adapter (AES 05 §14)

AES knows no language. Everything that depends on the stack lives in **three files of the project**, and nowhere else:

| File | What it holds |
|---|---|
| `ci/stack.sh` | The declaration (`ECOSYSTEMS`, `LANGUAGES`, `TOOLS`), one `<eco>_audit` per ecosystem, `stack_validate` (build, lint, tests of everything), `stack_task` (what a task's change can break) and optionally `stack_setup` |
| `.github/actions/aes-stack/action.yml` | The runtimes and tools CI installs. `aes.yml` and `aes-audit.yml` both use it, so they cannot disagree |
| `ci/stack.exempt` | Paths that are not the product (a one-off script, vendored code), each with a reason |

`ci/stack-check.sh` (AES's) compares what the repository contains, by `ci/ecosystems.tsv`, with that declaration, and **fails closed**:
- an ecosystem or a language that is present but not declared;
- a declared ecosystem without its audit;
- a tool in `TOOLS` that is not installed.

It runs in CI right after the setup, and in `aes-doctor.sh`. Libraries and frameworks inside an ecosystem (Material UI, Ant Design, Chakra, Rails, Expo, a new npm package) change **nothing**: the ecosystem's validate and audit already cover them. Only a new **ecosystem** (another package manager) or a new **language** touches the adapter.

## At inception (EN-001)

1. From the stack ADR, list the ecosystems and languages with `ci/ecosystems.tsv`'s ids. A React Native app with Expo, for example, is `npm` (or `yarn`/`pnpm`), `typescript`, plus `cocoapods` and `gradle` if the native folders are committed.
2. For each one, take its recipe from `references/ecosystems.md`:
   - **setup** goes in the action;
   - **validate** goes in `stack_validate`;
   - **audit** goes in `<eco>_audit`;
   - **tools** go in `TOOLS`;
   - and the inline-tests pattern, if the language has one.
3. Rules that are not negotiable:
   - **Nothing is optional in silence.** No `command -v x && …`, no `|| true`, and no `--if-present` on a check the project needs. If the tool is missing, the contract fails, and that is what we want.
   - **The audit audits.** Each `<eco>_audit` receives that ecosystem's files as arguments and audits each lockfile. A lockfile it cannot audit is a failure, never a silent skip.
   - **CI and local run the same commands.** `bash ci/validate.sh` and `bash ci/audit.sh` call the adapter.
   - **The same tools in both workflows:** they share the action.
   - **`stack_quick`** (2.12.0, optional but recommended): the checks that take seconds and run no tests (format, lint, typecheck, the comment width). `ci/aes-each-commit.sh` runs it before each commit and over a branch, so every commit that reaches dev builds on its own.
   - **`stack_task`** (2.25.0, **required**: `stack-check.sh` fails without it): the tests a task's change can break, for the end of the programmer's work. It receives the base ref (`origin/dev`, or the task it is stacked on) and runs the lint and the tests of what `git diff --name-only --no-renames "$1"...HEAD` touches **and of what depends on it**: a change in a shared contract tests both sides. When it cannot tell (a root manifest, a lockfile, a migration, a file of no known part), it runs `stack_validate`; with only documents, nothing. Any command that fails in it fails the gate, and it has 13 minutes (`AES_GATE_SECONDS`). `stack_task() { stack_validate; }` is honest only in a product with a single part. Recipes: `references/ecosystems.md`.
   - **A rule about the code is a lint rule** (2.8.0): `stack_validate` runs every convention a program can check, the width of comments included (`bash ci/aes-comment-width.sh <max> <paths>`, AES's), so `validate.sh` catches it on the role's machine (the `aes-harness` checklist, item 7).
4. EN-001's design note includes the adapter. Its CI proves it end to end on day one: `stack-check.sh --tools` green, `validate`, `audit`, and the walking skeleton's acceptance.
5. List in `ci/aes-images.txt` the container images CI uses, one per line, by the name the project uses (2.26.0): `bash ci/aes-images.sh missing` says which. CI then pulls its own copies, and not from a public registry that limits it. Whoever adds an image later adds its line in the same PR.
6. Write the recipes you used in the profile ("Stack adapter"), with any `ci/stack.exempt` entry and its reason.

## Mid-project: a new ecosystem or language

Something new arrives: a Python script, a native iOS folder, a second package manager, a service in Go. **The adapter changes first**, in a `spec/` PR, before the code that brings it:
- the design note of the task that introduces it says so;
- `aes-doctor` and CI name the exact missing piece.

That way the task's CI is green with the adapter already in place, instead of red with the stack. If what arrives is not the product (a one-off tool), exempt it with a reason instead.

## When the contract fails

- **In a PR:** read the `::error::AES stack:` line. It says what is present, an example file, and the fix. If the item really brings that, the adapter goes first in its own PR. If it does not, the file is in the wrong place or needs an exemption.
- **Locally:** `bash ci/stack-check.sh --tools`. A missing tool is installed on the machine. The same tool for CI goes in the action.

## Adding an ecosystem AES does not know

If the stack uses a package manager missing from `ci/ecosystems.tsv`, propose a row to the human for AES (id, `pkg`, the ERE of its manifests and lockfiles). Until it is in AES, the project cannot declare it: `stack-check` rejects an unknown id. For a language, add the row the same way. Assembly, for example, is already there.
