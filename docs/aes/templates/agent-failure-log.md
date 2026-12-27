# Agent failure log — [Project]

Failures observed in agents and the controls added to prevent them (AES 09). Observable facts are recorded, not judgements about the model.

Since 2.10.0 each item's failures live in its record, `docs/records/<ID>.md`, written by `aes-note.sh consolidate`. `node .claude/scripts/aes-lessons.mjs report` joins them all and says which patterns repeat and which decision each one needs (2.26.0). This is the format of an entry.

## FL-[NNN] — YYYY-MM-DD
- **Agent / harness / model:**
- **Task / story:**
- **Symptom:** [what the agent did]
- **Detected by:** [CI, guard, verifier, human review]
- **Probable cause:** [what was missing in the task, the context or the controls]
- **Pattern:** [the short name it shares with the failures that have the same cause, e.g. `interface-budget-short`]
- **Proposed control:** [its layer and the control, the highest one that fits (09 §2): `[arch]`, `[type]`, `[lint]`, `[script]`, `[hook]`, `[test]`; last, `[prose: why nothing above fits]`]
- **Approved by / date:** [only when the human accepts text for a pattern that repeats]

What happens later goes in the record of the item where it happens, under "Controls followed up":

| Date and time | Failure | Event | Evidence |
|---|---|---|---|
| | FL-US-005-1 | applied / verified / rejected | [where, and how it failed on the original mistake; or the later item where it did not repeat] |

### Example

## FL-007 — 2026-11-02
- **Agent / harness / model:** programmer / OpenCode / [model]
- **Task / story:** TASK-014 (US-005)
- **Symptom:** added pagination nobody asked for to the notifications list.
- **Detected by:** verifier ("functionality nobody asked for" signal).
- **Probable cause:** the task had no explicit "Out of scope".
- **Pattern:** task-without-out-of-scope
- **Proposed control:** [script] the guard fails if a T2/T3 task has an empty "Out of scope".
- **Approved by / date:** —
