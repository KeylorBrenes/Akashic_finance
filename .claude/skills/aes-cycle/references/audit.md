# The audit of the whole product (05 §15, 2.19.0)

Every review in the cycle looks at one task's diff. The audit looks at the product as it stands: drift from the architecture and the decisions, the same thing solved twice, weaknesses spread over several files, slow paths, and dead code.

## When
- **Before every release.** It is the first step of a release (`references/release-hotfix.md`). A release does not leave with an open Critical finding.
- **Every `AES_AUDIT_EVERY` closed items**, if the project sets it in `.claude/aes.env` (0 by default: only before a release). At each close, `bash .claude/scripts/aes-audit.sh due` says whether one is due. If it is, tell the human and propose it as the next session.

## How (one session, on the tip of `dev`)
1. **The deterministic pass:** `bash .claude/scripts/aes-audit.sh run <name>`. The name is the release (`REL-002`), or `AU-<yyyy-mm-dd>` between releases. It writes `.aes/audit/<name>/numbers.md` and the raw outputs. It needs no branch.
2. **The auditor**, with **A1**, in the background. Resolve its binding with `bash .claude/scripts/aes-bind.sh auditor dev`. **Recommended, not required:** a family other than the programmer's, since it audits that family's code. It is read-only, like the verifier. For Claude, `aes-wt.sh delegate` on a branch `audit/<name>` from `origin/dev`, then the subagent.
3. **You classify** each finding (02 §9.3), and check the Critical and Major ones against the code yourself. A finding without evidence is discarded, with the reason.
4. **One PR `spec/audit-<name>`:**
   - first, the feature map (03 §6), with no model: `p=$(aes-wt.sh open spec/audit-<name>)`, `aes-servers.sh start --web`, `node .claude/scripts/aes-features.mjs drive --stale --mark --cards "$p"`, `aes-servers.sh stop`. It tries again each feature whose code changed since it was last tried. `changed`: correct the card here, or it is a `BUG-NNN`;
   - `docs/audits/<name>.md`: the numbers against the previous audit, the findings, what was checked and found fine, and what was not checked;
   - each kept finding as a backlog row:
     - `BUG-NNN` with Severity, for behaviour (a security hole, a broken rule);
     - `CH-NNN`, for what does not change behaviour (a duplication to merge, dead code, a dependency);
   - the `[aes]` findings (the harness, not the product) go in the audit's report as proposals, never in the backlog (09 §2).
5. **The human decides:**
   - Critical findings: before the release, always;
   - Major findings: before the release, or the release waits for an explicit decision (the stabilization gate already counts open defects by severity);
   - Minor and Trivial findings: with priority, in the next release.

## A1 — the auditor
```
Project language: <AES_LANG>. Audit <name> of the product at <commit>, following your contract. The deterministic
pass is in .aes/audit/<name>/ (numbers.md and the raw outputs); the previous audit: <docs/audits/… or "none">.
Areas the human asked to look at closely: <list, or "none">. You are read-only: report the findings in your
contract's format, each with its evidence.
```
