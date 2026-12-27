# Something is slow

For an item whose result is speed or size, and for any change whose text promises "faster". No number, no claim.

1. **Write the decision before measuring:** what the user waits for, how long it takes today, what would be enough, and with what data (rows, size, users at once). "Faster" is not a criterion; "the month's report opens in under 1 s with 50,000 movements" is. The human sets the target: it is a visible decision (`D-NN`).
2. **Measure the base the way it is really used:** a release build, realistic data and settings, the whole path the user waits for. Write the command down: it is the item's reproduction.
3. **Find what bounds it, with a profile, before proposing anything.** Which resource or piece takes the time: a query (`EXPLAIN ANALYZE`), one core, the disk, the network, a wait. Reading the code gives hypotheses, not the cause. If the piece you want to change takes 10 % of the time, the most you can gain is 10 %.
4. **Choose the cheapest change that reaches the target**, in this order, and stop at the first one that does:
   1. do not do the work (nobody uses the result);
   2. do it once (it is repeated);
   3. do less (fewer rows, fewer columns, a page);
   4. do it later, or while nobody waits;
   5. do it at the same time as something else;
   6. do the same work cheaper.
5. **One change at a time, each with its measurement.** One that does not move the number is reverted, not left "just in case": the limit was somewhere else, so go back to step 3.
6. **Before and after, on the same machine and in turns:**
   `python3 .claude/scripts/aes-measure.py time --setup '<release build>' --expect '<what the output says when the work is done>' --limit '<what bounds it now>' -- <command>`
   It runs both commits five times each and gives the median, the range and the verdict. `NO DIFFERENCE` and `INCONCLUSIVE` are not a success. A number a load tool prints is measured with `--value`.
7. **The result must stay right:** the item's tests pass, and `aes-measure.py same` on the same command says the output did not change.

**As an AES item:** a T1 (`BUG-NNN` if it broke a written limit, `CH-NNN` if not). Its criterion is the target of step 1. Its `.verify` checks something that does not depend on the machine: the number of queries, that the index is used, the size of the response. A time limit in CI fails by itself on a slow runner: if there is no other way, leave a wide margin (ten times).

**G1 adds:** the line of `aes-measure.py` (before, after, range, runs, limit), what was tried and reverted, and what was not measured.
