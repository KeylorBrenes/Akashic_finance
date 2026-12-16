# Release, hotfix and back-merge (07 §8–9)

## Release (`dev` → `main`)
0. **The audit of the whole product** (05 §15, 2.19.0): `references/audit.md`, named after the release (`aes-audit.sh run REL-NNN`, the auditor, then `spec/audit-REL-NNN`). Its Critical findings are fixed first, and its Major ones are fixed or kept by an explicit decision of the human. The release goes on with the next step once the audit PR is merged.
1. `BASE=origin/dev bash ci/defect-gate.sh release ""` gives OK, and `git merge-base --is-ancestor origin/main origin/dev` is true. If not, first the back-merge or the stabilization batch.
   Then `bash .claude/scripts/aes-harness.sh --gaps` (2.8.1): each gap the release would carry is a `CH-NNN` row in the release's backlog change, for the next release, unless one already covers it. Tell the human the gaps in the release PR's body. It does not stop the release.
2. `p=$(aes-wt.sh open spec/REL-NNN)`: `docs/releases/REL-NNN.md` (AES's `templates/release.md`) and the items that ship marked `Released` in their backlog row (`node .claude/scripts/aes-backlog.mjs set <ID> Released`: `Released` is the one status a release writes in the backlog, not in the story); then `node .claude/scripts/aes-backlog.mjs sync`, which brings the other rows' column up to date from their stories (2.17.0). PR into `dev`; the human merges it.
3. The release PR: `agent-gh.sh pr create --base main --head dev --title "release: REL-NNN"`, notes in the body. Confirm gate, "main contained in dev" and full regression in the log.
4. **GATE:** the human merges it with a **merge commit** (not squash) and marks the version.
5. Immediately, the back-merge.

## Hotfix
A defect already in `main` whose route the human decided is a hotfix (recorded in the defect). It is the T1 path with these differences: every branch starts from `origin/main` (`aes-wt.sh open <branch> origin/main`, `git branch --no-track <branch> origin/main`), every PR goes to `--base main`, and the gate and the surface are read from `main`. Only a `BUG-NNN` can go this way.

## Back-merge, after each merge into `main`
1. `agent-gh.sh pr create --base dev --head main --title "chore: back-merge main → dev"`.
2. Conflicts: do not resolve them; tell the human which files (resolving them is changing code in `dev`, which no role is assigned).
3. Confirm `dev`'s regression. **GATE:** the human merges it with a **merge commit**.
