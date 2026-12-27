# ST-[NNN] — Stabilization batch after [US-NNN]

- **Track:** T1 (short path, 04 §10)
- **Status:** Draft / Ready / In Progress / In Review / Accepted
- **Reason:** the stabilization gate is closed (02 §9.2)
- **New dependencies:** none / [package and what for: approving this file approves them (06 §8)]
- **Session:** a single orchestrator session for the whole batch, with no new functionality

## Defects in the batch
| Defect | Severity | Story of origin | Criterion (correct behaviour) | Check | RED |
|---|---|---|---|---|---|
| BUG-[NNN] | | US-[NNN] | | `@BUG-[NNN]` / `.verify` | confirmed / no RED (approved) |

## Out of scope
[New functionality, refactorings not needed for the fixes, defects not listed above.]

## Tasks
[Grouped by change surface. Each one declares the defects it turns green in its `.criteria` (`BUG-NNN` per line).]

| ID | Defects | Surface | Status |
|---|---|---|---|

## Decisions
| ID | Question | Options | Decision | Who and when | Impact |
|---|---|---|---|---|---|

## Close
- Defects fixed (check green in CI and verifier):
- Defects still open and why:
- Checks added to the regression suite:
- New defects found (with severity):
- Gate after the batch: open / closed
- Human acceptance:
