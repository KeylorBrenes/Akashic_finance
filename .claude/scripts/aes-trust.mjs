#!/usr/bin/env node
// AES — Autonomy earned with evidence (standard/00 §8, 2.6): each track's record, from git and the backlog.
//
// For each track it counts, over the merges into the base branch:
//   merges     PRs merged (by the branch kind: chore/ = T0, task/ = story tasks, spec/, qa/, close/…)
//   reverts    merges later reverted (a "Revert" commit naming the merge or the PR)
//   escaped    items of that track with a defect (BUG-NNN) that names them as its origin in the backlog
//   streak     consecutive merges since the last revert or escaped defect
// and says whether T0 meets the profile's threshold to turn on automatic merging
// (AES_AUTOMERGE_T0_MIN in .claude/aes.env, 20 by default). It only recommends: the human turns it on
// with the repository variable AES_AUTOMERGE_T0=1, and one revert or escaped defect turns it off again.
//
// Usage: node .claude/scripts/aes-trust.mjs [--base origin/dev] [--json]
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const args = process.argv.slice(2);
const base = args.includes('--base') ? args[args.indexOf('--base') + 1] : 'origin/dev';
const git = (...a) => { try { return execFileSync('git', a, { encoding: 'utf8', maxBuffer: 64 << 20 }).trim(); } catch { return ''; } };
const root = git('rev-parse', '--show-toplevel');
const env = existsSync(join(root, '.claude/aes.env')) ? readFileSync(join(root, '.claude/aes.env'), 'utf8') : '';
const min = Number((env.match(/^AES_AUTOMERGE_T0_MIN="?(\d+)/m) || [])[1] || 20);

const trackOf = (branch) => {
  if (/^chore\//.test(branch)) return 'T0 maintenance';
  if (/^task\//.test(branch)) return 'tasks (T1–T3)';
  if (/^(qa|spec)\//.test(branch)) return 'specification and tests';
  if (/^close\//.test(branch)) return 'close';
  if (/^(dev|main)$/.test(branch)) return 'release / back-merge';
  return 'other';
};
const itemOf = (branch) => (branch.match(/(?:^|\/)((?:US|EN|BUG|CH|ST)-\d+)/) || [])[1] || '';

// Merges, oldest first: "Merge pull request #N from owner/branch".
const merges = git('log', base, '--merges', '--reverse', '--format=%H%x09%s')
  .split('\n').filter(Boolean)
  .map((l) => { const [sha, subject] = l.split('\t'); const m = subject.match(/^Merge pull request #(\d+) from [^/]+\/(.+)$/); return m ? { sha, pr: m[1], branch: m[2] } : null; })
  .filter(Boolean);
const reverts = git('log', base, '--format=%H%x09%s%x09%b%x1e').split('\x1e').map((x) => x.trim()).filter((x) => /\tRevert /.test(x));
const isReverted = (m) => reverts.some((r) => r.includes(m.sha.slice(0, 12)) || r.includes(m.sha) || new RegExp(`#${m.pr}\\b`).test(r) || r.includes(m.branch));

// Escaped defects: BUG rows of the backlog whose origin column names an item.
const escapedItems = new Set();
const backlog = join(root, 'docs/backlog.md');
if (existsSync(backlog)) {
  const lines = readFileSync(backlog, 'utf8').split(/\r?\n/);
  let head = null;
  for (const l of lines) {
    if (!l.trim().startsWith('|')) { head = null; continue; }
    const cells = l.split('|').slice(1, -1).map((c) => c.trim());
    if (cells.every((c) => /^:?-{3,}:?$/.test(c))) continue;
    if (!head) { head = cells.map((c) => c.toLowerCase()); continue; }
    if (!/^BUG-\d+/.test(cells[0] || '')) continue;
    const oi = head.findIndex((h) => /origin|origen/.test(h));
    const src = oi >= 0 ? cells[oi] : cells.join(' ');
    for (const m of src.matchAll(/\b((?:US|EN|CH|ST)-\d+)\b/g)) escapedItems.add(m[1]);
  }
}

const tracks = {};
for (const m of merges) {
  const t = trackOf(m.branch);
  const r = (tracks[t] ||= { merges: 0, reverts: 0, escaped: 0, streak: 0, items: new Set() });
  const bad = isReverted(m) || (itemOf(m.branch) && escapedItems.has(itemOf(m.branch)));
  r.merges++;
  if (isReverted(m)) r.reverts++;
  if (itemOf(m.branch) && escapedItems.has(itemOf(m.branch)) && !r.items.has(itemOf(m.branch))) { r.items.add(itemOf(m.branch)); r.escaped++; }
  r.streak = bad ? 0 : r.streak + 1;
}

const t0 = tracks['T0 maintenance'] || { merges: 0, reverts: 0, escaped: 0, streak: 0 };
const ready = t0.streak >= min;
if (args.includes('--json')) {
  console.log(JSON.stringify({ base, threshold: min, tracks: Object.fromEntries(Object.entries(tracks).map(([k, v]) => [k, { ...v, items: [...v.items] }])), t0Ready: ready }, null, 2));
} else {
  console.log(`AES trust record (${base})`);
  console.log('  track                      merges  reverts  escaped  streak');
  for (const [t, r] of Object.entries(tracks)) console.log(`  ${t.padEnd(26)} ${String(r.merges).padStart(6)} ${String(r.reverts).padStart(8)} ${String(r.escaped).padStart(8)} ${String(r.streak).padStart(7)}`);
  console.log(ready
    ? `T0 meets the threshold (${t0.streak} consecutive merges ≥ ${min}): the human MAY turn on automatic merging of T0 (bash .claude/scripts/aes-flow-setup.sh --t0, 00 §8).`
    : `T0 does not meet the threshold yet (${t0.streak} of ${min} consecutive merges without a revert or an escaped defect): T0 stays merged by the human.`);
  const tk = tracks['tasks (T1–T3)'];
  if (tk && !/^AES_APPROVALS="?ends/m.test(env)) console.log(`Tasks: ${tk.merges} merged, ${tk.reverts} reverted. The human MAY keep only the contract and the close of each item, and leave the tasks to the verifier and the flow (bash .claude/scripts/aes-approvals.sh ends, 00 §8).`);
  if (tk && /^AES_APPROVALS="?ends/m.test(env) && tk.reverts) console.log(`Tasks: ${tk.reverts} reverted with AES_APPROVALS="ends". Look at why before the next item (bash .claude/scripts/aes-approvals.sh all goes back).`);
  if (!ready && t0.reverts + t0.escaped > 0) console.log('If automatic merging of T0 is on, turn it off: bash .claude/scripts/aes-flow-setup.sh --no-t0');
}
