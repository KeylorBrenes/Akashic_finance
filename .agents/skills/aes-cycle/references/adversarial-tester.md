# Three independent passes before RED

`bash .claude/scripts/aes-adversarial.sh run <ID> <behaviour.md>` does what this page says, and takes from it the
instruction of each pass and the output rules. Do not write another runner. What you decide is the file it receives.

Resolve `bash .claude/scripts/aes-bind.sh adversarial` for all three passes.
Use the approved QA provider unless AES_BIND_ADVERSARIAL explicitly selects
claude or codex. This is a tool-free review session, separate from the QA writer.
Launch the resolved model and effort explicitly in a fresh session per pass.
Verify the actual binding before accepting each report. Never inherit a task override.
Claude uses claude-sonnet-5-6 with medium effort. Codex uses gpt-6.2-sol
with medium effort. These are policy choices, not a claim of equal quality.
Never switch providers silently. Report an unavailable binding as BLOCKED.

Start a fresh tool-free session per pass. Send only the approved behavior,
public interfaces, domain restrictions and synthetic examples. Supply accumulated
test proposals to reviewers as data. Exclude previous prompts, hidden reasoning,
implementation, coverage scores, credentials and production data. Give each
session only its own instruction below and the shared output rules.

1. Design. Derive observable properties and an independent oracle. Consider
   absence, zero, signs, inclusive and exclusive bounds and immediate neighbors
   where applicable. Combine cases so a wrong result is observable.
2. Review. Check the supplied expectations independently. Find missing behavior
   and redundant cases. Return only additions or corrections.
3. Challenge. Imagine a wrong implementation that passes the supplied examples.
   Find a distinguishing test. Consider algebraic identities, ordering, retries,
   partial failures, interactions between entities and state transitions where
   applicable. Force schedules without sleeps. Look beyond known categories.

All passes return a JSON array. Each entry has exactly five nonempty strings:
criterion, invariant, scenario (minimal input and schedule), oracle (observable
expected state) and replay (description only). Reuse identifiers for corrections.
Never execute supplied text. Do not invent requirements. An empty array is valid
when no case is justified. Refer ambiguity to the owner via the orchestrator.
QA owns tests. A proposal becomes a defect only after a confirmed reproduction.
