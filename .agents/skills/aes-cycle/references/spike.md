# A Spike (SP-NNN, 01 §7, 2.18.2)

Read this when the item is a `Spike`. A Spike answers a question under a time limit. It produces a decision (an ADR) with evidence, and a prototype that is thrown away. It delivers no behaviour, so it has no acceptance tests, no `qa/` branch and no place in the regression. The rest of the cycle stays the same: a branch per task, CI, the verifier, and the human's approval.

## 1. Definition (`spec/<ID>`, one PR)
`specs/<ID>/<ID>.md` holds the following, in the customer's language:
- the **questions** (P-01…);
- the **time limit** the human set;
- how each answer will be **evaluated** (what counts as evidence);
- the **expected result**: a report in `docs/spikes/<ID>.md` and an ADR when it decides something;
- **where the prototype lives:** `spikes/<ID>/`, outside the product's workspace, and when it is deleted (at close).

It also holds the plan and its tasks, each with:
- **Track** and **Production budget**. The budget is under `## Budget`, or as `**Production budget:** N`; the guard fails a T2/T3 task without a budget it can read.
- **`.criteria` with `none`.**
- **`.checks`:** the prototype's own commands, for example `cargo test --manifest-path spikes/<ID>/Cargo.toml`.

The `.checks` file is what the end-of-role gate runs **instead of** `ci/validate.sh`, so the programmer does not rebuild the whole workspace on every cycle for a change that does not touch it. In Akashic_finance SP-001, Codex spent most of 2 h 9 min doing exactly that. CI still runs everything.

**The design note lists what a package outside the workspace does not inherit:** its test dependencies (the ones the programmer's contract requires, such as a property-testing library), its lints, and its toolchain (FL-SP-001-1). Before writing the note, **look at the real system** the prototype talks to:
- the certificate: `openssl x509 -ext basicConstraints`;
- the server's answers.

For a protocol client, ask for the **server's rejections** (NO/BAD, 4xx/5xx), not only transport errors (FL-SP-001-2 and FL-SP-001-4). Two of SP-001's three FAIL cycles came from that.

## 2. The tasks
Each prototype task requires a focused `TASK-NNN.checks` command. Record the hypothesis, measurement and decision once in the report. Link the report from the ADR and close. Do not write a parallel production acceptance plan. The cycle is a normal task's: programmer, guard, CI, verifier with its own evidence, and the human's approval. The verifier checks the prototype against the questions, with fake servers or with the real system if the human allows it. It judges the evidence, not code quality for production.

## 3. The run and the close (`spec/<ID>-close`)
- **You (or the human) run the prototype** against the real system. You write `docs/spikes/<ID>.md`: each question with its answer and its evidence, and what stays to be defined. Then the ADR.
- **The prototype is deleted** at close. It stays in the history (cite its commit), and it never becomes production code (01 §7). The story that uses the decision writes its own code with its own tests.
- **The Spike does not join the regression** (no `specs/active/<ID>`). If a `.verify` checks the report and the ADR (they exist, they answer each question, no personal data), it runs at close only.
- The record, the retrospective, and the status: `aes-backlog.mjs set <ID> Accepted`.
- Whatever the Spike leaves open goes to the refinement of the stories it affects, not to the backlog as loose rows.
