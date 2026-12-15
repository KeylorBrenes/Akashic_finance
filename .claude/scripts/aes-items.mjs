#!/usr/bin/env node
// AES — Which backlog items can be taken now, and the reservation of the one a session works on
// (standard/04 §11). Always on since 2.6.5: with one orchestrator it costs nothing, and the human opens a
// second one whenever an independent item is free, with nothing to turn on.
//
// It reads docs/backlog.md (the same tables as aes-board.mjs) and, for each item that is not accepted:
//   blocked   an item in its "Requires" column is not accepted yet
//   taken     another orchestrator has it (a reservation, .aes/locks/item-<ID>), or it is in progress
//             (a branch qa/<ID>, spec/<ID>…, task/<ID>/… or chore/<ID>-… on origin or here)
//   free      it can be taken now
// Usage:
//   node .claude/scripts/aes-items.mjs [--release REL-001]   the free items, by priority, then the rest
//   node .claude/scripts/aes-items.mjs claim <ID>            reserves it: fails if another session has it;
//                                                            an item in progress with no reservation is resumed
//   node .claude/scripts/aes-items.mjs release <ID>          frees the reservation (at close)
//   node .claude/scripts/aes-items.mjs overlap <ID>          (2.10.0) the files this item touches, or plans to,
//        that another item in progress touches too. Before delegating QA, a task or a T0: the brief then tells
//        the role not to edit them (add a function or a file instead), or the PR waits for the other one
//        ("Depends on: #N"). What each item touches: its open branches' changes against origin/dev, and the
//        surfaces of its tasks (specs/<ID>/*.scope). docs/ and specs/ are left out: each item writes its own.
//        Exit 1 if there is an overlap (aes-todo #105: US-006 and US-008 both changed one test helper).
// Exit: 0, or 1 if claim fails or overlap finds one.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { effectiveStatus } from './aes-backlog.mjs';

const git = (...a) => { try { return execFileSync('git', a, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { return ''; } };
const root = dirname(git('rev-parse', '--path-format=absolute', '--git-common-dir'));

const norm = (h) => h.trim().replace(/[`*]/g, '').toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '');
const cells = (l) => l.split('|').slice(1, -1).map((c) => c.trim());
const blank = (v) => (v === '—' || v === '-' || v === undefined ? '' : v);
const md = readFileSync(join(root, 'docs/backlog.md'), 'utf8').split(/\r?\n/);
let head = null; const rows = [];
for (let i = 0; i < md.length; i++) {
  if (!md[i].trim().startsWith('|') || !/^\s*\|?\s*:?-{3,}/.test(md[i + 1] ?? '')) continue;
  const h = cells(md[i]).map(norm);
  if (h.includes('id') && (h.includes('titulo') || h.includes('title')) && h.some((x) => ['estado', 'status', 'state'].includes(x))) {
    head = h; for (let j = i + 2; j < md.length && md[j].trim().startsWith('|'); j++) rows.push(cells(md[j]));
    break;
  }
}
if (!head) { console.error('aes-items: no items table in docs/backlog.md.'); process.exit(2); }
const c = (...n) => head.findIndex((h) => n.includes(h));
const C = { id: c('id'), req: c('requiere', 'requires', 'depends on'), st: c('estado', 'status', 'state'), pr: c('prioridad', 'priority'), rel: c('release'), title: c('titulo', 'title') };
const items = rows.map((r) => ({
  id: blank(r[C.id]), req: blank(r[C.req] ?? '').split(/[,\s]+/).filter(Boolean), status: effectiveStatus(root, blank(r[C.id]), blank(r[C.st])) || 'Draft',   // 2.17.0: the story's, if any
  priority: blank(r[C.pr] ?? ''), release: blank(r[C.rel] ?? ''), title: blank(r[C.title] ?? ''),
})).filter((i) => i.id);
const DONE = new Set(['accepted', 'released', 'done', 'aceptada', 'aceptado']);
const byId = new Map(items.map((i) => [i.id, i]));
if (process.argv[2] === 'overlap') git('fetch', '-q', '--prune', 'origin');
const branches = git('branch', '-a', '--format=%(refname:short)').split('\n');
const locks = join(root, '.aes/locks');
const lockOf = (id) => join(locks, `item-${id}`);
const reservedBy = (id) => (existsSync(join(lockOf(id), 'owner')) ? readFileSync(join(lockOf(id), 'owner'), 'utf8').trim() : '');
const branchOf = (id) => branches.find((x) => new RegExp(`^(origin/)?((qa|spec)/${id}($|-)|task/${id}/|chore/${id}-)`).test(x)) || '';
const takenBy = (id) => {
  const r = reservedBy(id); if (r) return `reserved (${r})`;
  const b = branchOf(id); return b ? `in progress: ${b}` : '';
};

const [cmd, arg] = process.argv.slice(2);
const relFilter = process.argv.includes('--release') ? process.argv[process.argv.indexOf('--release') + 1] : '';
const state = (i) => {
  const missing = i.req.filter((r) => !DONE.has(norm(byId.get(r)?.status ?? '')));
  if (missing.length) return { s: 'blocked', why: `requires ${missing.join(', ')}` };
  const t = takenBy(i.id);
  return t ? { s: 'taken', why: t } : { s: 'free', why: '' };
};

if (cmd === 'claim' || cmd === 'release') {
  const id = arg; if (!id || !byId.has(id)) { console.error(`aes-items: ${id || '(none)'} is not in the backlog.`); process.exit(2); }
  if (cmd === 'release') { rmSync(lockOf(id), { recursive: true, force: true }); console.log(`aes-items: ${id} released.`); process.exit(0); }
  git('fetch', '-q', 'origin');
  const st = state(byId.get(id));
  const r = reservedBy(id);
  if (r) { console.error(`aes-items: another session has ${id} (${r}). If that session ended: node .claude/scripts/aes-items.mjs release ${id}`); process.exit(1); }
  if (st.s === 'blocked') { console.error(`aes-items: ${id} is blocked: ${st.why}.`); process.exit(1); }
  // In progress with no reservation: a new session resuming it (after /clear, or the next day).
  if (st.s === 'taken') console.log(`aes-items: ${id} is ${st.why}; resuming it.`);
  mkdirSync(locks, { recursive: true });
  try { mkdirSync(lockOf(id)); } catch { console.error(`aes-items: ${id} was reserved a moment ago by another session.`); process.exit(1); }
  writeFileSync(join(lockOf(id), 'owner'), `pid=${process.ppid} since=${new Date().toISOString()}\n`);
  console.log(`aes-items: ${id} reserved for this session. Free it at close: node .claude/scripts/aes-items.mjs release ${id}`);
  process.exit(0);
}

if (cmd === 'overlap') {
  const id = arg; if (!id || !byId.has(id)) { console.error(`aes-items: ${id || '(none)'} is not in the backlog.`); process.exit(2); }
  const skip = (p) => /^(docs|specs)\//.test(p);
  const toRe = (g) => new RegExp('^' + g.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*\*\/?/g, '\u0000').replace(/\*/g, '[^/]*').replace(/\?/g, '[^/]').replace(/\u0000/g, '.*') + '$');
  const prefix = (g) => g.split(/[*?[]/)[0];
  const touches = (x) => {
    const refs = branches.filter((b) => b.startsWith('origin/') && new RegExp(`^origin/((qa|spec)/${x}($|-)|task/${x}/|chore/${x}-)`).test(b));
    const files = new Set(), globs = new Set(), where = [];
    for (const r of refs) {
      const changed = git('diff', '--name-only', `origin/dev...${r}`).split('\n').filter((p) => p && !skip(p));
      changed.forEach((p) => files.add(p)); if (changed.length) where.push(r.replace('origin/', ''));
    }
    for (const r of ['origin/dev', ...refs]) {
      for (const s of git('ls-tree', '-r', '--name-only', r, `specs/${x}/`).split('\n').filter((p) => p.endsWith('.scope'))) {
        git('show', `${r}:${s}`).split('\n').map((l) => l.replace(/#.*/, '').trim()).filter((l) => l && !l.startsWith('!') && !skip(l)).forEach((g) => globs.add(g));
      }
    }
    return { files, globs, where };
  };
  const hit = (a, b) => {
    const out = new Set();
    for (const f of a.files) if (b.files.has(f) || [...b.globs].some((g) => toRe(g).test(f))) out.add(f);
    for (const f of b.files) if ([...a.globs].some((g) => toRe(g).test(f))) out.add(f);
    for (const g of a.globs) for (const h of b.globs) {
      const p = prefix(g), q = prefix(h);
      if (p && q && (p.startsWith(q) || q.startsWith(p))) out.add(g === h ? g : `${g} ~ ${h}`);
    }
    return [...out];
  };
  const mine = touches(id);
  const others = items.filter((i) => i.id !== id && !DONE.has(norm(i.status)) && branchOf(i.id));
  let found = 0;
  for (const o of others) {
    const h = hit(mine, touches(o.id));
    if (!h.length) continue;
    found++;
    console.log(`${id} and ${o.id} (in progress: ${branchOf(o.id).replace('origin/', '')}) touch the same:`);
    for (const p of h.slice(0, 12)) console.log(`  ${p}`);
    if (h.length > 12) console.log(`  … ${h.length - 12} more`);
  }
  if (!found) { console.log(`aes-items: nothing ${id} touches is being changed by another item in progress.`); process.exit(0); }
  console.log('Brief the role not to edit those files (add a function or a file instead), or make this PR wait for the other one (Depends on: #N).');
  process.exit(1);
}

const open = items.filter((i) => !DONE.has(norm(i.status)) && (!relFilter || i.release === relFilter));
const prio = (p) => (/^P(\d)/i.test(p) ? Number(p.slice(1)) : 9);
const list = open.map((i) => ({ ...i, ...state(i) })).sort((a, b) => prio(a.priority) - prio(b.priority));
for (const s of ['free', 'taken', 'blocked']) {
  const g = list.filter((i) => i.s === s);
  if (!g.length) continue;
  console.log(`${s === 'free' ? 'Free now' : s === 'taken' ? 'Taken' : 'Blocked'} (${g.length}):`);
  for (const i of g.slice(0, s === 'blocked' ? 8 : 50)) console.log(`  ${i.id.padEnd(7)} ${i.priority.padEnd(3)} ${i.release.padEnd(8)} ${i.why ? `[${i.why}] ` : ''}${i.title.slice(0, 90)}`);
  if (s === 'blocked' && g.length > 8) console.log(`  … ${g.length - 8} more`);
}
