#!/usr/bin/env node
// AES — The task graph of an item: what can run now, in parallel, and what waits (standard/04 §5).
//
// Reads specs/<ID>/TASK-*.md (its "**Depends on:**" line) and TASK-*.scope, from the working copy
// or from a ref, and the state of each task in git:
//   merged       its branch task/<ID>/<TASK> was merged into the base (a merge commit names it)
//   in progress  its branch exists (local or origin) and is not merged
//   ready        every dependency is met: start it now
//   waiting      a code dependency is not merged yet
// "Depends on:" accepts none (or —), TASK-NNN (it needs that task's code: it starts after its merge)
// and TASK-NNN (contract) (it only needs the interface contract of the design note: it starts now,
// against the contract, and its PR opens once TASK-NNN is merged and the branch is updated with dev).
//
// It also checks that the tasks that would run at the same time have disjoint surfaces: two
// .scope files that can match the same file must not run in parallel (04 §5). It cannot be
// proved for any two globs, so it is conservative: a shared file, or one glob's fixed prefix
// inside the other's with compatible extensions, counts as an overlap. A task stacked on the other
// (aes-wt.sh open <task> <parent task>, 2.25.0) is not one: it already has its changes.
//
// Usage: node .claude/scripts/aes-graph.mjs <ID> [--base origin/dev] [--ref <ref>] [--json]
// Exit: 0 = no overlap among the tasks that can run now, 1 = overlap (do not run them in parallel),
//       2 = usage or format error (an unknown task in "Depends on:", a cycle).
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';

const args = process.argv.slice(2);
const id = args.find((a) => !a.startsWith('--') && !['--base', '--ref'].includes(args[args.indexOf(a) - 1]));
const opt = (n, d) => (args.includes(n) ? args[args.indexOf(n) + 1] : d);
const base = opt('--base', 'origin/dev');
const ref = opt('--ref', '');
const asJson = args.includes('--json');
if (!id) {
  console.error('Usage: node .claude/scripts/aes-graph.mjs <ID> [--base origin/dev] [--ref <ref>] [--json]');
  process.exit(2);
}

const git = (...a) => {
  try { return execFileSync('git', a, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }); } catch { return ''; }
};
const dir = `specs/${id}`;
const list = ref
  ? git('ls-tree', '--name-only', `${ref}:${dir}`).split('\n').filter(Boolean)
  : existsSync(dir) ? readdirSync(dir) : [];
const read = (f) => (ref ? git('show', `${ref}:${dir}/${f}`) : existsSync(`${dir}/${f}`) ? readFileSync(`${dir}/${f}`, 'utf8') : '');

const tasks = list.filter((f) => /^TASK-\d+\.md$/.test(f)).sort().map((f) => f.replace(/\.md$/, ''));
if (!tasks.length) { console.error(`AES graph: no tasks in ${dir}${ref ? ` at ${ref}` : ''}.`); process.exit(2); }

const parseDeps = (text) => {
  const m = text.match(/^\s*-?\s*\*\*(?:Depends on|Depende de):\*\*\s*(.*)$/mi);
  if (!m || /^\s*(none|ninguna|—|-)?\s*$/i.test(m[1])) return [];
  return [...m[1].matchAll(/(TASK-\d+)\s*(\((?:contract|contrato)\))?/gi)].map((d) => ({ task: d[1].toUpperCase(), contract: !!d[2] }));
};
const scopeOf = (t) => read(`${t}.scope`).split(/\r?\n/).map((l) => l.replace(/#.*/, '').trim()).filter(Boolean);

const merged = new Set(
  tasks.filter((t) => git('log', base, '--merges', '-E', '--format=%s', `--grep=task/${id}/([A-Z0-9-]+\\+)*${t}($|[^0-9+]|\\+)`).trim() !== ''),
);
const branches = git('branch', '-a', '--format=%(refname:short)').split('\n');
const started = (t) => branches.some((b) => new RegExp(`^(origin/)?task/${id}/([A-Z0-9-]+\\+)*${t}(\\+[A-Z0-9+-]+)?$`).test(b));

const criteriaOf = (t) => read(`${t}.criteria`).split(/\r?\n/).map((l) => l.replace(/#.*/, '').trim()).filter(Boolean);
const info = Object.fromEntries(tasks.map((t) => [t, { deps: parseDeps(read(`${t}.md`)), scope: scopeOf(t), criteria: criteriaOf(t) }]));
for (const t of tasks) {
  for (const d of info[t].deps) {
    if (!info[d.task]) { console.error(`AES graph: ${t} depends on ${d.task}, which is not a task of ${id}.`); process.exit(2); }
  }
}
// Cycle check (depth-first).
const seen = {}; const visit = (t, path) => {
  if (seen[t] === 1) { console.error(`AES graph: dependency cycle ${[...path, t].join(' → ')}.`); process.exit(2); }
  if (seen[t] === 2) return; seen[t] = 1;
  for (const d of info[t].deps) visit(d.task, [...path, t]);
  seen[t] = 2;
};
tasks.forEach((t) => visit(t, []));

const state = {};
for (const t of tasks) {
  if (merged.has(t)) state[t] = 'merged';
  else if (started(t)) state[t] = 'in progress';
  else if (info[t].deps.every((d) => merged.has(d.task) || d.contract)) state[t] = 'ready';
  else state[t] = 'waiting';
}
const prBlockedBy = (t) => info[t].deps.filter((d) => !merged.has(d.task)).map((d) => d.task);

// Overlap between two scopes (conservative).
const files = git('ls-files').split('\n').filter(Boolean);
const toRe = (g) => new RegExp('^' + g.replace(/[.+^${}()|\\]/g, '\\$&').replace(/\*\*\//g, '\u0001').replace(/\*\*/g, '\u0002')
  .replace(/\*/g, '[^/]*').replace(/\?/g, '[^/]').replace(/\u0001/g, '(.*/)?').replace(/\u0002/g, '.*') + '$');
const prefix = (g) => g.replace(/[*?[].*$/, '');
const ext = (g) => (g.match(/\.([A-Za-z0-9]+)$/) || [])[1] || '';
const globsOverlap = (a, b) => {
  if (a === b) return true;
  const ra = toRe(a), rb = toRe(b);
  if (files.some((f) => ra.test(f) && rb.test(f))) return true;
  if (ra.test(b) || rb.test(a)) return true;
  const pa = prefix(a), pb = prefix(b);
  if (!(pa.startsWith(pb) || pb.startsWith(pa))) return false;
  const ea = ext(a), eb = ext(b);
  return !ea || !eb || ea === eb;
};
const overlaps = (x, y) => {
  const hits = [];
  for (const a of info[x].scope) for (const b of info[y].scope) if (globsOverlap(a, b)) hits.push(`${a} ~ ${b}`);
  return hits;
};

const active = tasks.filter((t) => state[t] === 'ready' || state[t] === 'in progress');
const conflicts = [];
// A task stacked on another (2.25.0, 04 §5) starts from its work: aes-wt.sh open recorded that branch as its base.
const parentOf = (t) => (git('config', '--get', `branch.task/${id}/${t}.aesbase`).trim().match(/(TASK-\d+)$/) || [])[1];
const stacked = (x, y) => { for (let t = parentOf(x), n = 0; t && n < 9; t = parentOf(t), n++) if (t === y) return true; return false; };
for (let i = 0; i < active.length; i++) {
  for (let j = i + 1; j < active.length; j++) {
    const hits = overlaps(active[i], active[j]);
    if (hits.length && !stacked(active[i], active[j]) && !stacked(active[j], active[i])) conflicts.push({ a: active[i], b: active[j], hits });
  }
}

// Signs of a split that would force an integration group (2.3, 04 §5): warnings, before Ready.
const warnings = [];
for (const t of tasks) {
  for (const d of info[t].deps.filter((x) => x.contract)) {
    const c = info[d.task].criteria;
    if (!c.some((x) => /^none$/i.test(x))) {
      warnings.push(`${t} depends on the contract of ${d.task}, but ${d.task}'s .criteria is not "none": if its criteria need ${t}'s code, ${d.task}'s CI cannot pass alone. Give ${d.task} "none" (technical tests of its note) or merge them in one task.`);
    }
  }
}
const owners = {};
for (const t of tasks) for (const c of info[t].criteria.filter((x) => /^(AC|BUG)-\d+$/i.test(x))) (owners[c] ||= []).push(t);
for (const [c, ts] of Object.entries(owners)) if (ts.length > 1) warnings.push(`${c} is in the .criteria of ${ts.join(' and ')}: a criterion that only turns green with several tasks belongs to the last one.`);
// A criterion in a .criteria with nothing that checks it stops CI ("There are no acceptance tests for @…", 2.19.2,
// Akashic_finance FL-US-001-2: AC-04 had no test of its own by a design decision). Once QA's tests exist (some
// criterion of the item is tagged), every listed one needs its tag in tests/acceptance/ or a .verify of its own.
const tagged = (() => {
  const g = ref ? git('grep', '-ho', '-E', `@${id}-(AC|BUG)-[0-9]+`, ref, '--', 'tests/acceptance')
    : git('grep', '-ho', '--untracked', '-E', `@${id}-(AC|BUG)-[0-9]+`, '--', 'tests/acceptance');
  return new Set(g.split('\n').filter(Boolean).map((l) => l.replace(/^[^@]*@/, '').replace(`${id}-`, '').toUpperCase()));
})();
const verifies = new Set(list.filter((f) => f.endsWith('.verify')).map((f) => f.replace(/\.verify$/, '').replace(`${id}-`, '').toUpperCase()));
if (tagged.size) {
  for (const [c, ts] of Object.entries(owners)) {
    if (!tagged.has(c.toUpperCase()) && !verifies.has(c.toUpperCase())) {
      warnings.push(`${c} is in the .criteria of ${ts.join(', ')}, but no acceptance test carries @${id}-${c} and there is no ${c}.verify: CI will stop on it. Take it out of the .criteria (and say which task's tests cover it) or have QA tag it.`);
    }
  }
}

if (asJson) {
  console.log(JSON.stringify({ id, base, tasks: tasks.map((t) => ({ task: t, state: state[t], deps: info[t].deps, prWaitsFor: prBlockedBy(t) })), conflicts, warnings }, null, 2));
} else {
  console.log(`AES graph of ${id} (base ${base})`);
  for (const t of tasks) {
    const deps = info[t].deps.length ? info[t].deps.map((d) => d.task + (d.contract ? ' (contract)' : '')).join(', ') : 'none';
    const note = (state[t] === 'ready' || state[t] === 'in progress') && prBlockedBy(t).length
      ? ` — its PR opens after ${prBlockedBy(t).join(', ')} merges, updated with ${base.replace(/^origin\//, '')}` : '';
    console.log(`  ${t}  ${state[t].padEnd(11)}  depends on: ${deps}${note}`);
  }
  const ready = tasks.filter((t) => state[t] === 'ready');
  console.log(`Start now: ${ready.length ? ready.join(', ') : '(none)'}`);
  if (conflicts.length) {
    console.log('Overlapping surfaces (they must not run at the same time; narrow the .scope or add a dependency):');
    for (const c of conflicts) console.log(`  ${c.a} / ${c.b}: ${c.hits.join('; ')}`);
    const { a, b } = conflicts[0];
    console.log(`Once one of them is finished (In Review), stack the other on it instead of waiting for its merge: bash .claude/scripts/aes-wt.sh open task/${id}/${b} task/${id}/${a}`);
  } else if (active.length > 1) {
    console.log(`Disjoint surfaces: ${active.join(', ')} can run in parallel.`);
  }
  for (const w of warnings) console.log(`WARN ${w}`);
}
process.exit(conflicts.length ? 1 : 0);
