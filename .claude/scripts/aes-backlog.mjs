#!/usr/bin/env node
// AES — Each item's status in its own file, and a row-wise merge of docs/backlog.md (2.17.0, 02 §11).
//
// Why: every item used to mark its status in its row of docs/backlog.md (Ready, Accepted). Git calls two
// changes on adjacent lines a conflict, so items in parallel (BUG-001…BUG-004, rows one under the other)
// collided in the backlog on every Ready and every close, and each collision cost a merge, a push and a
// new CI run (Akashic_finance #20, #22).
//
// The rule now: once an item has its story file (specs/<ID>/<ID>.md, from Ready on), its status lives
// there, in its "Status"/"Estado" line, and an item's PRs do not touch its backlog row. Each item writes its
// own file, so two items never collide. The backlog's Status column holds the status of items without a
// story file (Draft, a new defect, a short-path chore) and `Released`, which only the release PR (or a
// hotfix) writes, one at a time. The board, aes-items.mjs and the stabilization gate read the effective
// status: `Released` if the column says so; else the story's, if it has one; else the column's. `sync`
// copies the stories' status into the column, in the release PR, so the file reads right on GitHub too.
//
// Usage:
//   node .claude/scripts/aes-backlog.mjs status [<ID>…]        effective status (ID, status, where from)
//   node .claude/scripts/aes-backlog.mjs set <ID> <status>     in the story file if it exists, else the row
//                                                              (Released: always the row, at release)
//   node .claude/scripts/aes-backlog.mjs sync [--check]        the column takes each story's status
//                                                              (--check: exit 1 if it would change anything)
//   node .claude/scripts/aes-backlog.mjs merge <base> <ours> <theirs>
//        a three-way merge row by row (aes-sync.sh uses it): two items that change different rows, or add
//        rows at the same place, are not a conflict. Writes the result to <ours>. Exit 1 if two sides
//        changed the same row differently, or the text around the tables conflicts (left to a person).
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ID_RE = /^[A-Z]{2,4}-\d+$/;
const STATUS_LINE = /^(\s*[-*]?\s*\*\*(?:Estado|Status|State)(?:\*\*:|:\*\*)\s*)(.*?)\s*$/im;
const norm = (h) => h.trim().replace(/[`*]/g, '').toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '');
const cells = (l) => l.split('|').slice(1, -1).map((c) => c.trim());
const isSep = (l) => /^\s*\|?\s*:?-{3,}/.test(l ?? '');
const rowId = (l) => { if (!l.trim().startsWith('|')) return ''; const c = cells(l)[0]?.replace(/`/g, '') ?? ''; return ID_RE.test(c) ? c : ''; };
// What the merge keys a line by: an item row by its ID; a note ("- US-001: …", several per item) by itself,
// so two items that each add a note never collide.
const NOTE_RE = /^\s*[-*]\s+[A-Z]{2,4}-\d+:\s/;
const keyOf = (l) => rowId(l) || (NOTE_RE.test(l) ? `note:${l.trimEnd()}` : '');

/** The status a story file declares, or '' (content of specs/<ID>/<ID>.md). */
export function storyStatus(text) {
  if (!text) return '';
  // Only the header block, before the first section: a "Status" further down is some other thing.
  const headBlock = text.split(/^##\s/m)[0];
  const m = headBlock.match(STATUS_LINE);
  // The state only: "Accepted (fixed in ST-001, PR #14)" → "Accepted".
  return m ? m[2].replace(/[`*]/g, '').split(/\s+[(—–]|,|;/)[0].trim() : '';
}
const isReleased = (s) => /^(released|liberad[oa])$/i.test((s ?? '').trim());

/** Reads a story file from the working tree (root) or from a git ref ("ref:" given). */
export function readStory(root, id, ref = '') {
  const rel = `specs/${id}/${id}.md`;
  if (ref) {
    try { return execFileSync('git', ['-C', root, 'show', `${ref}:${rel}`], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }); } catch { return ''; }
  }
  const p = join(root, rel);
  return existsSync(p) ? readFileSync(p, 'utf8') : '';
}

/** The effective status of an item: its story's if it declares one, else the backlog column's. */
export function effectiveStatus(root, id, columnStatus, ref = '') {
  if (isReleased(columnStatus)) return columnStatus;
  return storyStatus(readStory(root, id, ref)) || columnStatus;
}

// --- The items table of a backlog -----------------------------------------------------------------
function itemsTable(lines) {
  for (let i = 0; i < lines.length; i++) {
    if (!lines[i].trim().startsWith('|') || !isSep(lines[i + 1])) continue;
    const head = cells(lines[i]).map(norm);
    const st = head.findIndex((h) => ['estado', 'status', 'state'].includes(h));
    if (head.includes('id') && (head.includes('titulo') || head.includes('title')) && st >= 0) {
      let j = i + 2; while (j < lines.length && lines[j].trim().startsWith('|')) j++;
      return { start: i + 2, end: j, idCol: head.indexOf('id'), stCol: st };
    }
  }
  return null;
}
function setCell(line, col, value) {
  const parts = line.split('|');           // ["", c0, c1, …, ""]
  parts[col + 1] = ` ${value} `;
  return parts.join('|');
}

// --- merge -----------------------------------------------------------------------------------------
// The file is seen as text with "runs" of item rows (lines whose first cell is an ID). The text without
// the rows (each run replaced by a marker) is merged line by line by git; each run is merged by ID.
function split(text) {
  // Each run is named by its section (the last heading) and its order in it, so a run that only one side
  // has (the first note of an empty section) still lines up with an empty one on the others.
  const lines = text.split('\n'); const skel = []; const runs = new Map(); let heading = ''; let k = 0;
  for (let i = 0; i < lines.length; i++) {
    if (/^#{1,6}\s/.test(lines[i])) { heading = lines[i].trim(); k = 0; }
    if (keyOf(lines[i])) {
      const run = []; while (i < lines.length && keyOf(lines[i])) run.push(lines[i++]);
      i--; const name = `${heading}#${k++}`; skel.push(`@@AES-ROWS ${name}@@`); runs.set(name, run);
    } else skel.push(lines[i]);
  }
  return { skel, runs };
}
function mergeRuns(base, ours, theirs) {
  const map = (run) => new Map(run.map((l) => [keyOf(l), l]));
  const B = map(base), O = map(ours), T = map(theirs);
  const pick = (id) => {
    const b = B.get(id), o = O.get(id), t = T.get(id);
    if (o === t) return { line: o };
    if (o === b) return { line: t };          // only theirs changed it (or deleted / added it)
    if (t === b) return { line: o };          // only ours did
    return { conflict: id };
  };
  const out = []; const placed = new Set(); const conflicts = [];
  const emit = (id) => {
    if (placed.has(id)) return; placed.add(id);
    const r = pick(id); if (r.conflict) { conflicts.push(id); return; }
    if (r.line !== undefined) out.push(r.line);
  };
  // Ours' order first (it already has the base's), then what only theirs added, after its predecessor.
  for (const l of ours) emit(keyOf(l));
  for (const id of B.keys()) emit(id);       // deleted by ours but changed by theirs → conflict, else gone
  theirs.forEach((l, k) => {
    const id = keyOf(l); if (placed.has(id)) return;
    const r = pick(id); placed.add(id);
    if (r.conflict) { conflicts.push(id); return; }
    if (r.line === undefined) return;
    let at = out.length;
    for (let p = k - 1; p >= 0; p--) { const q = out.indexOf(theirs[p]); if (q >= 0) { at = q + 1; break; } }
    out.splice(at, 0, r.line);
  });
  return { out, conflicts };
}
export function mergeBacklog(baseText, oursText, theirsText) {
  const b = split(baseText), o = split(oursText), t = split(theirsText);
  const dir = execFileSync('mktemp', ['-d'], { encoding: 'utf8' }).trim();
  const f = (n, s) => { const p = join(dir, n); writeFileSync(p, s.skel.join('\n')); return p; };
  const fo = f('ours', o), fb = f('base', b), ft = f('theirs', t);
  try { execFileSync('git', ['merge-file', '-q', fo, fb, ft], { stdio: 'ignore' }); } catch {
    execFileSync('rm', ['-rf', dir]); return { conflicts: ['(text outside the tables)'] };
  }
  const skel = readFileSync(fo, 'utf8').split('\n'); execFileSync('rm', ['-rf', dir]);
  const conflicts = []; const out = [];
  for (const line of skel) {
    const m = line.match(/^@@AES-ROWS (.*)@@$/);
    if (!m) { out.push(line); continue; }
    const r = mergeRuns(b.runs.get(m[1]) ?? [], o.runs.get(m[1]) ?? [], t.runs.get(m[1]) ?? []);
    conflicts.push(...r.conflicts); out.push(...r.out);
  }
  return { text: out.join('\n'), conflicts };
}

// --- CLI -------------------------------------------------------------------------------------------
function main(argv) {
  const [cmd, ...rest] = argv;
  if (cmd === 'merge') {
    const [base, ours, theirs] = rest;
    if (!theirs) { console.error('usage: aes-backlog.mjs merge <base> <ours> <theirs>'); return 2; }
    const rd = (p) => (existsSync(p) ? readFileSync(p, 'utf8') : '');
    const r = mergeBacklog(rd(base), rd(ours), rd(theirs));
    if (r.conflicts.length) { console.error(`aes-backlog: both sides changed: ${r.conflicts.join(', ')}`); return 1; }
    writeFileSync(ours, r.text); return 0;
  }
  let root;
  try { root = dirname(execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim()); } catch { root = process.cwd(); }
  // In a worktree, the files are the worktree's own.
  try { root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { /* keep */ }
  const file = join(root, 'docs/backlog.md');
  if (!existsSync(file)) { console.error('aes-backlog: no docs/backlog.md.'); return 2; }
  const text = readFileSync(file, 'utf8'); const eol = text.includes('\r\n') ? '\r\n' : '\n';
  const lines = text.split(/\r?\n/); const tab = itemsTable(lines);
  if (!tab) { console.error('aes-backlog: no items table (ID, Title, Status) in docs/backlog.md.'); return 2; }
  const rowsById = new Map();
  for (let i = tab.start; i < tab.end; i++) { const id = cells(lines[i])[tab.idCol]?.replace(/`/g, ''); if (id) rowsById.set(id, i); }
  const colOf = (i) => (cells(lines[i])[tab.stCol] ?? '').trim();

  if (cmd === 'status') {
    const ids = rest.length ? rest : [...rowsById.keys()];
    for (const id of ids) {
      const i = rowsById.get(id); const col = i === undefined ? '' : colOf(i);
      const st = isReleased(col) ? '' : storyStatus(readStory(root, id));
      console.log(`${id}\t${st || col || '?'}\t${st ? `specs/${id}/${id}.md` : 'docs/backlog.md'}`);
    }
    return 0;
  }
  if (cmd === 'set') {
    const [id, ...v] = rest; const value = v.join(' ').trim();
    if (!id || !value) { console.error('usage: aes-backlog.mjs set <ID> <status>'); return 2; }
    const story = join(root, `specs/${id}/${id}.md`);
    if (existsSync(story) && !isReleased(value)) {
      const s = readFileSync(story, 'utf8');
      if (storyStatus(s) !== '' || STATUS_LINE.test(s.split(/^##\s/m)[0])) {
        writeFileSync(story, s.replace(STATUS_LINE, (_, pre) => `${pre}${value}`));
        console.log(`${id}: ${value} (specs/${id}/${id}.md; its backlog row is not touched)`); return 0;
      }
      console.error(`aes-backlog: specs/${id}/${id}.md has no Status line in its header: add "- **Status:** …".`); return 2;
    }
    const i = rowsById.get(id);
    if (i === undefined) { console.error(`aes-backlog: ${id} is not in the backlog.`); return 2; }
    lines[i] = setCell(lines[i], tab.stCol, value); writeFileSync(file, lines.join(eol));
    console.log(`${id}: ${value} (docs/backlog.md: it has no story file yet)`); return 0;
  }
  if (cmd === 'sync') {
    const check = rest.includes('--check'); let changed = 0;
    for (const [id, i] of rowsById) {
      const st = storyStatus(readStory(root, id));
      if (st && !isReleased(colOf(i)) && st !== colOf(i)) { console.log(`${id}: ${colOf(i) || '—'} → ${st}`); lines[i] = setCell(lines[i], tab.stCol, st); changed++; }
    }
    if (check) return changed ? 1 : 0;
    if (changed) writeFileSync(file, lines.join(eol));
    console.log(changed ? `${changed} row(s) brought up to date from the story files.` : 'The backlog column already matches the story files.');
    return 0;
  }
  console.error('usage: aes-backlog.mjs status [<ID>…] | set <ID> <status> | sync [--check] | merge <base> <ours> <theirs>');
  return 2;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) process.exit(main(process.argv.slice(2)));
