# A skill of the project (09 §8, 2.26.0)

A **procedure** the project needs again and someone had to work out: how to regenerate a file, prepare a kind of test data, drive an awkward screen. A **rule** ("never do X") is not a skill: it is a control on the ladder (09 §2).

## When
- a role lost time finding the steps of something that will come back (its report, or a finding note, says so);
- the human explained how to do the same thing twice;
- a pattern whose cause is "nobody knew how", not "nobody checked".

Not for what happened once, nor for what a script can do whole: write the script, and at most a skill of three lines that says when to run it. Look first: `node .claude/scripts/aes-learn.mjs list`. Correct the one that exists before writing another.

## How
1. On `spec/skill-<name>` (`aes-wt.sh open`): `node .claude/scripts/aes-learn.mjs new <name> "<Use it when… (the words a role would have in mind)>"`.
2. Fill it in from **the commands that were run and worked**, in the notes, the report or the log. Not from memory, and nothing "just in case": a step nobody ran is an assumption. Short: 900 words at most.
3. **A clean run before anyone relies on it.** Commit it and delegate a role that did not take part, on that branch, with only: *"<the real task>. Use the skill `.claude/skills/<name>/SKILL.md` and follow it as written. Say where it was wrong, incomplete or made you guess."* Every guess is a defect of the skill: correct it and run it again, whole.
4. `node .claude/scripts/aes-learn.mjs tried <name> "<role and model, on what, result>"`, `… check`, commit, PR into `dev`. **GATE:** the human's merge approves it. Tell them in one line what it does and what it saves.

## Afterwards
- A role that used it and found it wrong says so in its report: correct it in the next `spec/` PR and try it again. `check` refuses one that changed and was not tried, or that names a file that is gone.
- When a script, a type or a tool makes the procedure unnecessary, the same change deletes the skill.
