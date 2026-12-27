# A refactor: the structure changes, the behaviour does not

For an item whose only result is structure, and for the structural step a story needs first. A `struct:` commit inside a task does not need this file.

**Not this:** if it also adds or fixes something, split it. The refactor merges first, with the behaviour pinned; the feature or the defect is its own item. A rename or a format with no decision is a T0 (`short-path.md`).

It is a T1 chore (`CH-NNN`), with these differences:

1. **Say what gets simpler, in one line**, and how it will be seen: fewer branches, a wrapper with one caller gone, two copies that become one, an invalid state that can no longer be written. If you cannot write that line, there is no refactor. That line is the item's result for the human.
2. **Pin the behaviour before touching anything.** Types and lint are not a pin.
   - Find what the area does and who uses it: `aes-map.sh symbol <name>` for each piece that moves.
   - Which tests would fail if that behaviour changed? If there are none, QA writes them first, in the suite of the story that owns the behaviour. They **pass** on the current code: they are characterization tests, not RED, and go in no `.criteria`.
   - The criterion is `AC-01`: "the behaviour stays". Its check is `specs/<ID>/<ID>-AC-01.verify`, which runs those tests and starts with `# aes: no-red refactor: the behaviour must stay`. The human accepts that in the PR.
3. **Name the target shape in the design note**: modules, types and who calls whom, as if it were written today. It must remove something. A shape that only adds a layer is not worth the change.
4. **Commit plan, in this order:** delete what is dead; move, in steps that keep the pin green; then simplify. Everyone who used the old piece moves in the same item and the old one is deleted: no two ways left alive.
   - Too many callers for one task: one task per group of callers, and the last one deletes the old piece.
   - Search a renamed name in plain text too (`git grep`): strings, documents, workflows.
5. **Prove it on the real thing**, besides the pin: `python3 .claude/scripts/aes-measure.py same -- <a command that prints what the area produces>` runs the base and the branch and compares their output. With an interface: the same screens before and after, with the same data. The verifier runs it and pastes the output.
6. **Is it worth keeping?** The verifier compares the result with the line of step 1. If it did not get simpler, it is not merged: that is a good result too, and is said.

**G1 adds:** what is simpler now, the pin it was held against, the output of `aes-measure.py same`, and what was left out.
