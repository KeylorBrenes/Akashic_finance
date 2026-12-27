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
//        that another item in progress touches too. Before delegating QA, a task or a T0: check for shared
//        contracts and declare real dependencies
//        ("Depends on: #N"). What each item touches: its open branches' changes against origin/dev, and the
//        surfaces of its tasks (specs/<ID>/*.scope). Per-item records are excluded.
//        Exit 1 if there is an overlap (aes-todo #105: US-006 and US-008 both changed one test helper).
// Exit: 0, or 1 if claim fails or overlap finds one.
import { execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
// A new item has its number (allocate) before its row, which reaches dev with the contract (2.26.0): until then it
// could not be reserved, and another session's `overlap` did not see it.
const allocated = join(root, '.aes', 'allocated');
for (const id of existsSync(allocated) ? readdirSync(allocated) : []) {
  if (byId.has(id) || !(id === arg || takenBy(id))) continue;
  const item = { id, req: [], status: 'Draft', priority: '', release: '', title: '(new, its row is not in dev yet)' };
  items.push(item); byId.set(id, item);
}
// Allocations are permanent in this clone. A crash may leave a gap, never a duplicate.
if (cmd === 'allocate') {
  if (!/^[A-Z]{2,4}$/.test(arg ?? '')) throw Error('Usage: aes-items.mjs allocate <US|BUG|CH|…>');
  const dir = join(root, '.aes', 'allocated');
  mkdirSync(dir, { recursive: true });
  const ids = [...byId.keys(), ...branches];
  for (const ref of ['origin/dev', 'origin/main']) ids.push(git('show', ref + ':docs/backlog.md'));
  let n = 0;
  for (const text of ids) for (const m of text.matchAll(new RegExp(`\\b${arg}-(\\d+)\\b`, 'g'))) n = Math.max(n, Number(m[1]));
  if (!Number.isSafeInteger(n + 1)) throw Error('Invalid item number');
  for (;;) {
    const id = arg + '-' + String(++n).padStart(3, '0');
    try { mkdirSync(join(dir, id)); }
    catch (e) { if (e.code === 'EEXIST') continue; throw e; }
    console.log(id);
    process.exit(0);
  }
}
const relFilter = process.argv.includes('--release') ? process.argv[process.argv.indexOf('--release') + 1] : '';
const state = (i) => {
  const missing = i.req.filter((r) => !DONE.has(norm(byId.get(r)?.status ?? '')));
  if (missing.length) return { s: 'blocked', why: `requires ${missing.join(', ')}` };
  const t = takenBy(i.id);
  return t ? { s: 'taken', why: t } : { s: 'free', why: '' };
};

if (cmd === 'claim' || cmd === 'release') {
  const id = arg; if (!id || !byId.has(id)) { console.error(`aes-items: ${id || '(none)'} is not in the backlog.`); process.exit(2); }
  const session = process.env.AES_SESSION_ID || process.env.CODEX_THREAD_ID || '';
  if (cmd === 'release') {
    const owner = reservedBy(id);
    const recorded = owner.match(/session=(\S+)/)?.[1];
    if ((!owner || (recorded && session !== recorded)) && !process.argv.includes('--recover')) {
      console.error('AES: reservation belongs to another session or is incomplete. Inspect before recovery.');
      process.exit(1);
    }
    rmSync(lockOf(id), { recursive: true, force: true });
    console.log(`aes-items: ${id} released.`);
    process.exit(0);
  }
  git('fetch', '-q', 'origin');
  const st = state(byId.get(id));
  const r = reservedBy(id);
  if (r) { console.error(`aes-items: another session has ${id} (${r}). If that session ended: node .claude/scripts/aes-items.mjs release ${id}`); process.exit(1); }
  if (st.s === 'blocked') { console.error(`aes-items: ${id} is blocked: ${st.why}.`); process.exit(1); }
  // In progress with no reservation: a new session resuming it (after /clear, or the next day).
  if (st.s === 'taken') console.log(`aes-items: ${id} is ${st.why}; resuming it.`);
  mkdirSync(locks, { recursive: true });
  try { mkdirSync(lockOf(id)); } catch { console.error(`aes-items: ${id} was reserved a moment ago by another session.`); process.exit(1); }
  writeFileSync(join(lockOf(id), 'owner'), `pid=${process.ppid} since=${new Date().toISOString()} session=${session}\n`);
  if (process.env.AES_SESSION_ID && /^[A-Z]+-\d+$/.test(id)) {
    const dir = join(git("rev-parse", "--path-format=absolute", "--git-common-dir"), "aes-usage");
    mkdirSync(dir, {recursive:true});
    appendFileSync(join(dir,id), process.env.AES_SESSION_ID + "\n");
  }
  console.log(`aes-items: ${id} reserved for this session. Free it at close: node .claude/scripts/aes-items.mjs release ${id}`);
  process.exit(0);
}

if (cmd === 'overlap') {
  const id = arg; if (!id || !byId.has(id)) { console.error(`aes-items: ${id || '(none)'} is not in the backlog.`); process.exit(2); }
  const skip = (p) => /^docs\/records\//.test(p);
  const toRe = (g) => new RegExp('^' + g.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*\*\/?/g, '\u0000').replace(/\*/g, '[^/]*').replace(/\?/g, '[^/]').replace(/\u0000/g, '.*') + '$');
  const prefix = (g) => g.split(/[*?[]/)[0];
  const touches = (x) => {
    const refs = branches.filter((b) => new RegExp(`^(origin/)?((qa|spec)/${x}($|-)|task/${x}/|chore/${x}-)`).test(b));
    const files = new Set(), globs = new Set(), where = [];
    for (const record of git('worktree', 'list', '--porcelain', '-z').split('\0\0')) {
      const fields = record.split('\0');
      const name = fields.find(v => v.startsWith('branch refs/heads/'))?.slice(18);
      if (!refs.includes(name)) continue;
      const cwd = fields[0].slice(9);
      const pending = [...git('-C', cwd, 'diff', '--name-only', '-z', 'HEAD').split('\0'),
                       ...git('-C', cwd, 'ls-files', '-o', '--exclude-standard', '-z').split('\0')];
      for (const f of pending.filter(Boolean)) {
        if (!skip(f)) files.add(f);
        if (f.startsWith('specs/' + x + '/') && f.endsWith('.scope') && existsSync(join(cwd, f))) {
          for (const line of readFileSync(join(cwd, f), 'utf8').split('\n')) {
            const pattern = line.split('#')[0].trim();
            if (pattern && !pattern.startsWith('!')) globs.add(pattern);
          }
        }
      }
    }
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
  const others = items.filter((i) => i.id !== id && !DONE.has(norm(i.status)) && takenBy(i.id));
  let found = 0;
  for (const o of others) {
    const h = hit(mine, touches(o.id));
    if (!h.length) continue;
    found++;
    console.log(`${id} and ${o.id} (in progress: ${takenBy(o.id)}) touch the same:`);
    for (const p of h.slice(0, 12)) console.log(`  ${p}`);
    if (h.length > 12) console.log(`  … ${h.length - 12} more`);
  }
  if (!found) { console.log(`aes-items: nothing ${id} touches is being changed by another item in progress.`); process.exit(0); }
  console.log('Advisory overlap. Check contracts. Only a confirmed incompatible task waits.');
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
