# The integration train (07 §10.1, 2.18.0)

Read this when the repository has `AES_TRAIN=1` (a repository variable; `aes-flow-setup.sh --train` sets it). Then approved PRs that touch the same files **board** together (label `aes:train`) instead of merging one by one, and nobody brings `dev` into them. They go into `dev` together, with one CI run and, if they collide, one resolution. A PR that overlaps no other waiting PR merges by itself, as without the train (2.20.0). **The flow builds the train by itself** (`aes-flow.yml`, 2.20.0): when the cars are ready, after a landing, and every hour.

## What changes for your item
- **Your PRs:** you do the same thing up to the approval: CI, verifier, human approval. **If it overlaps no other approved PR waiting to merge, no PR is on board and no train is open, it merges by itself as without the train.** Otherwise it boards, and the flow builds the train: you only wait (`aes-ci.sh <n> --merged`). If no train appears after 15 minutes (no app in CI, an older `dev`), `aes-ci.sh` ends with exit 5: build it yourself (`aes-train.sh build`, then `land`). Do not run `aes-sync.sh` on it, and do not bring `dev` in: the train resolves conflicts with `dev` and with the other cars. `aes-ci.sh <n> --merged` keeps waiting until the train lands; GitHub marks your PR as merged when its commits reach `dev`.
- **A task that needs another one's code** (`Depends on: TASK-NNN`) waits until the train with that task lands, as it waited for the merge before. A `(contract)` dependency does not wait: program it now.
- **The close PR** boards like any other.

## Running the train by hand (when the flow cannot: no app in CI; one train at a time)
The flow does all of this by itself. A car whose conflict no tool resolves, or that changes workflows (the app may not push them), is set aside with a comment and `aes:conflict`; the train leaves without it. It goes on by itself after a new commit on it (its orchestrator brings `dev` in with `aes-sync.sh` once the train lands), with its approval kept; a car with workflows is merged by the human. By hand:
1. `bash .claude/scripts/aes-train.sh status` lists the boarded PRs and whether each one is ready: approved, its CI green, and for a task, the verifier's PASS on its head.
2. `bash .claude/scripts/aes-train.sh build` (`--max 4` by default; `--exclude N,…` leaves a PR out) makes `train/<stamp>` from `dev` and merges the ready cars in order, each one a merge commit `aes-train: <branch> (#N)`. Some conflicts resolve themselves:
   - the backlog, row by row;
   - the lists that every item appends to;
   - any conflict `git rerere` has already seen resolved once.
3. **Exit 3: conflicts that need their owner.** The train's worktree keeps the merge in progress. The script lists each file with its owner and the cars that touched it. Use **one session per owner** for all of the files:
   - code: `bash .claude/scripts/aes-wt.sh delegate <train branch>`, then the **programmer** with **T1**, as a Claude Code subagent whatever its binding, because the merge in progress lives in that worktree. On a train branch the hook only lets it write the listed files.
   - `tests/acceptance/`: the **qa** role, with T1 for its files.
   - `docs/` and `specs/`: you.

   Then run `bash .claude/scripts/aes-train.sh continue`. It checks that no conflict markers are left, commits that car's merge, and goes on with the remaining cars. `rerere` records each resolution, so the same conflict does not come back.
4. It pushes `train/<stamp>` and opens one PR into `dev`. Its CI runs `kind=train`: the acceptance that each car's own CI asked for (criteria and `.verify`), plus the full regression of the result.
   - **Every resolution was automatic:** `aes-flow.yml` approves the train, and it merges when CI is green.
   - **Something was resolved by hand (by you, a role, or `rerere`):** the train needs the human's approval. Tell them which merge commits to look at (`git show --cc <commit>`).
   - **Either way:** if the train carries files that CODEOWNERS assigns to the human (`specs/`, `tests/acceptance/`), GitHub still asks for their approval. That is one click for the whole train, not one per PR.
5. `bash .claude/scripts/aes-train.sh land` waits for the merge. It then removes the label, deletes the cars' branches, and cleans up the worktree.

## Red train
The failing acceptance tests carry their item's tag (`@US-007-AC-02`), and the tag names the car. `bash .claude/scripts/aes-train.sh drop <N>` takes that car off and closes the train; the flow builds the next one with the rest (by hand, without the flow, it rebuilds it itself). The flow says on the train's PR when its CI is red. The PR you dropped goes back to its orchestrator, who looks at it against `dev` once the train lands (a FAIL cycle if the cause is in its code), and it boards again by itself when a new commit fixes it. If the failure has no tag (a build error), read which car's files it points to.

## Size
Run 2 to 4 cars per train, often. A train is worth building as soon as two cars are ready, or one has waited half a day. A huge train piles up conflicts that nobody understands, which is the integration hell that CI exists to avoid.

## T1 — resolve the train's conflicts
```
AES train <train branch>: resolve the merge conflicts in the files below, in this worktree, with the merge in
progress. Files: <files the script listed for you>. Both sides were approved as they are: <car being merged> (#N,
<item and what it does>) and what the train already has (<earlier cars that touched these files>). Keep what
BOTH meant: no feature of either side is lost, and neither side's tests change meaning. If keeping both is not
possible without a design decision, do not choose: report BLOCKED with the two options. Do not touch other files.
Do not commit or merge anything else: the orchestrator commits the merge with aes-train.sh continue. Run the
project's checks (bash ci/validate.sh) before finishing, and report what you kept from each side in each file.
```
