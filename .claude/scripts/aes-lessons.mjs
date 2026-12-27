#!/usr/bin/env node
// AES — What the project's failures teach, across items (2.26.0, standard/09 §2–3). It reads every record
// (docs/records/*.md, the older docs/agent-failure-log.md, in English or Spanish) and the notes of the items in
// progress. No network, no model, and it writes nothing: aes-note.sh does.
//
//   node .claude/scripts/aes-lessons.mjs report           what repeats and what decision each one needs, a few lines
//   node .claude/scripts/aes-lessons.mjs patterns         the known patterns, with a symptom of each
//   node .claude/scripts/aes-lessons.mjs similar "<text>" the recorded failures that read most like this one
//   node .claude/scripts/aes-lessons.mjs known <slug>     exit 0 and its cases, or 1 if nobody used that pattern
//   node .claude/scripts/aes-lessons.mjs event <FL-ID> <event> "<where>" ["<proof>"] [--item <ID>]
//                                                         checks a row of "Controls followed up" (aes-note.sh control)
//   node .claude/scripts/aes-lessons.mjs check <ID>       the close's gate: exit 1 if one of the item's failures has no
//                                                         cause, no pattern, no control, or repeats with only text
//
// A pattern is a short name (slug) shared by the failures with the same cause. Nobody edits another item's record: what
// happens to its control later is a row in the record of the item that applied or checked it, so two closes never
// touch the same file. The rows: applied, verified, rejected, approved (text is accepted for a repeated failure),
// pattern (names an older failure's pattern).
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';

const git = (...a) => { try { return execFileSync('git', a, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { return ''; } };
const root = process.env.AES_LESSONS_ROOT || git('rev-parse', '--show-toplevel') || process.cwd();
const common = git('rev-parse', '--path-format=absolute', '--git-common-dir');
const main = common ? dirname(common) : root;
const read = (f) => { try { return readFileSync(f, 'utf8').replace(/\r/g, ''); } catch { return ''; } };
const list = (d) => { try { return readdirSync(d); } catch { return []; } };
const es = /^AES_LANG="?es/m.test(read(join(root, '.claude/aes.env')));
const t = (en, sp) => (es ? sp : en);

const EVENTS = ['applied', 'verified', 'rejected', 'approved', 'pattern'];
const SLUG = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const FL = /^FL-(?:([A-Z]+-\d+)-)?\d+$/;
const ITEM = /\b[A-Z]{2,4}-\d{3,}\b/g;
const DETERMINISTIC = /\[(lint|type|arch|script|test|hook)\]/;
const blank = (v) => !v || /^[—–-]*$/.test(v.trim());
const cells = (l) => l.trim().replace(/^\||\|$/g, '').split(/(?<!\\)\|/).map((c) => c.trim().replace(/\\\|/g, '|'));

const FIELDS = [
  ['symptom', /^(Symptom|S[ií]ntoma)$/i], ['cause', /^(Probable cause|Causa probable)$/i],
  ['control', /^(Proposed control|Control propuesto|Control added|Control añadido)$/i],
  ['approved', /^(Approved by \/ date|Aprobado por \/ fecha)$/i], ['verified', /^(Verified in|Verificado en)$/i],
  ['pattern', /^(Pattern|Patr[oó]n)$/i], ['detected', /^(Detected by|Detectado por)$/i],
];
const failures = [], events = [], blocks = [], closed = new Map();

function parse(text, item) {
  let entry = null, field = null, section = '';
  for (const line of text.split('\n')) {
    const h = line.match(/^##+\s+(.*)$/);
    if (h) {
      const f = h[1].match(/^(FL-[A-Z0-9-]*\d)\b\s*(?:[—–-]\s*(\d{4}-\d{2}-\d{2}))?/);
      section = f ? '' : h[1]; field = null;
      entry = f ? { id: f[1], date: f[2] ?? '', item: f[1].match(FL)?.[1] ?? item } : null;
      if (entry) failures.push(entry);
      continue;
    }
    if (entry) {
      const m = line.match(/^\s*- \*\*([^*]+?):?\*\*:?\s*(.*)$/);
      if (m) {
        field = FIELDS.find(([, re]) => re.test(m[1].trim()))?.[0] ?? null;
        if (field) entry[field] = m[2].trim();
      } else if (field && line.trim()) entry[field] = `${entry[field]} ${line.trim()}`.trim();
      continue;
    }
    if (!/^\|\s*(\d{4}-|[A-Z`]|[a-z])/.test(line)) continue;
    const c = cells(line);
    if (EVENTS.includes(c[2]) && FL.test(c[1])) events.push({ date: c[0], fl: c[1], kind: c[2], evidence: c[3] ?? '', item });
    else if (/^(Control blocks|Bloqueos de los hooks)/.test(section) && /^\d+$/.test(c[2] ?? '')) blocks.push({ rule: c[0], role: c[1], n: Number(c[2]), item });
    else if (/^(Metrics|M[eé]tricas)/.test(section) && c[0] === item) closed.set(item, (c[2] ?? '').slice(0, 10));
  }
}
parse(read(join(root, 'docs/agent-failure-log.md')), '');
for (const f of list(join(root, 'docs/records')).filter((x) => x.endsWith('.md')).sort()) parse(read(join(root, 'docs/records', f)), basename(f, '.md'));

// The notes of the items in progress: date | agent | symptom | detected by | control [| cause | pattern].
const pending = [];
for (const id of list(join(main, '.aes/items'))) {
  if (failures.some((f) => f.item === id)) continue;   // already in its record: the notes stay until the close is merged
  const dir = join(main, '.aes/items', id);
  for (const line of read(join(dir, 'failures-pending.md')).split('\n').filter((l) => /^\| \d{4}-/.test(l))) {
    const c = cells(line);
    pending.push({ id: `${id} (note)`, note: true, item: id, date: c[0], symptom: c[2], control: c[4], cause: c[5], pattern: c[6] });
  }
  for (const line of read(join(dir, 'controls-pending.md')).split('\n').filter((l) => /^\| \d{4}-/.test(l))) {
    const c = cells(line);
    if (EVENTS.includes(c[2])) events.push({ date: c[0], fl: c[1], kind: c[2], evidence: c[3] ?? '', item: id });
  }
}

const byId = new Map(failures.map((f) => [f.id, f]));
for (const e of events) if (e.kind === 'pattern' && byId.has(e.fl)) byId.get(e.fl).pattern = e.evidence;
const slugOf = (f) => (blank(f.pattern) ? '' : f.pattern.replace(/[`*]/g, '').trim().split(/\s/)[0]);
const groups = new Map();
for (const f of [...failures, ...pending]) { const s = slugOf(f); if (s) groups.set(s, [...(groups.get(s) ?? []), f]); }

const short = (s, n = 110) => { const x = (s ?? '').replace(/\s+/g, ' ').trim(); return x.length > n ? `${x.slice(0, n - 1)}…` : x; };
const STOP = new Set('the a an of to in on and or with for not was were is it its that this no de la el en y o que un una los las del al se con por para sin su sus lo le como mas pero fue ya'.split(' '));
const words = (s) => new Set((s ?? '').toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').split(/[^a-z0-9_.-]+/).map((w) => w.replace(/^[.-]+|[.-]+$/g, '')).filter((w) => w.length > 2 && !STOP.has(w)));
function similar(text) {
  const a = words(text);
  return [...failures, ...pending].map((f) => {
    const b = words(`${f.symptom} ${f.cause ?? ''} ${f.control ?? ''}`), both = [...a].filter((w) => b.has(w)).length;
    return { f, both, score: a.size && b.size ? both / Math.min(a.size, b.size) : 0 };
  }).filter((x) => x.both >= 3 && x.score >= 0.3).sort((x, y) => y.score - x.score).slice(0, 3);
}
const label = (f) => slugOf(f) || t('no pattern yet', 'sin patrón todavía');

// Items closed after a date in which the pattern did not appear again.
const closesAfter = (date, cases) => [...closed].filter(([id, end]) => end > date.slice(0, 10) && !cases.some((f) => f.item === id)).length;
const last = (cases, kind) => events.filter((e) => e.kind === kind && cases.some((f) => f.id === e.fl)).sort((a, b) => a.date.localeCompare(b.date)).at(-1);
const deterministic = (f) => DETERMINISTIC.test(f.control ?? '');

const [cmd = 'report', ...args] = process.argv.slice(2);

if (cmd === 'patterns') {
  for (const [slug, cases] of [...groups].sort((a, b) => b[1].length - a[1].length)) console.log(`${slug} (${cases.length}): ${short(cases[0].symptom)}`);
  if (!groups.size) console.log(t('No patterns yet.', 'Todavía no hay patrones.'));
} else if (cmd === 'known') {
  const cases = groups.get(args[0] ?? '');
  if (!cases) process.exit(1);
  for (const f of cases) console.log(`${f.id}: ${short(f.symptom)}\n    ${short(f.control)}`);
} else if (cmd === 'similar') {
  for (const { f } of similar(args.join(' '))) console.log(`  ${f.id} [${label(f)}]: ${short(f.symptom)}`);
} else if (cmd === 'event') {
  const at = args.indexOf('--item'), item = at >= 0 ? args.splice(at, 2)[1] : '';
  const [id, kind, where = '', proof = ''] = args, f = byId.get(id);
  const no = (m) => { console.error(`aes-lessons: ${m}`); process.exit(1); };
  if (!EVENTS.includes(kind)) no(`the event is one of: ${EVENTS.join(', ')}`);
  if (!f) no(`${id} is not in docs/records/ or docs/agent-failure-log.md. A control is followed up once its failure is recorded.`);
  if (blank(where)) no('say where (applied, verified), why (rejected), who and when (approved) or the name (pattern).');
  if (kind === 'pattern' && !SLUG.test(where)) no(`"${where}" is not a pattern's name: lower case words joined with "-".`);
  if (kind === 'applied') {
    // What it cites must exist: a commit, a path, a pull request, an item or a version of AES.
    const cited = where.split(/[\s,;()]+/).filter(Boolean);
    const real = cited.some((w) => /^#\d+$/.test(w) || /^v?\d+\.\d+\.\d+$/.test(w) || /^[A-Z]{2,4}-\d{3,}$/.test(w)
      || (/^[0-9a-f]{7,40}$/.test(w) && git('cat-file', '-t', w) === 'commit') || (/[/.]/.test(w) && existsSync(join(root, w.replace(/:\d+$/, '')))));
    if (!real) no('"applied" cites where the control lives: a commit, a file, a pull request (#12), an item or an AES version.');
    if (deterministic(f) && blank(proof)) no('a check is applied once it was seen FAILING on the original mistake: add that as the last argument (the command and what it said).');
  }
  if (kind === 'verified' && !(where.match(ITEM) ?? []).some((i) => i !== f.item)) no(`"verified" names a later item where it did not happen again (not ${f.item || id}).`);
  if (item && kind === 'verified' && item === f.item) no(`${item} is the item that failed: a later one verifies it.`);
} else if (cmd === 'check') {
  const id = args[0] ?? '', mine = failures.filter((f) => f.item === id), problems = [];
  for (const f of mine) {
    const say = (m) => problems.push(`${f.id}: ${m}`);
    if (blank(f.cause)) say(t('no probable cause. If it is unknown, write what was ruled out.', 'sin causa probable. Si no se conoce, escribe qué se descartó.'));
    if (blank(f.control)) say(t('no control. If none is worth it, write "none: <why>".', 'sin control. Si ninguno vale la pena, escribe «ninguno: <por qué>».'));
    const slug = slugOf(f);
    if (!slug) {
      const like = similar(`${f.symptom} ${f.cause ?? ''}`).filter((x) => x.f.id !== f.id);
      say(t('no pattern: the name its cause shares with other failures', 'sin patrón: el nombre que su causa comparte con otros fallos')
        + (like.length ? t('. It reads like ', '. Se parece a ') + like.map((x) => `${x.f.id} [${label(x.f)}]`).join(', ') : '') + '.');
    } else if (!SLUG.test(slug)) say(t(`"${slug}" is not a pattern's name: lower case words joined with "-".`, `«${slug}» no es un nombre de patrón: palabras en minúscula unidas con "-".`));
    else {
      const cases = groups.get(slug).filter((x) => !x.note);
      const accepted = !blank(f.approved) || last(cases, 'approved');
      if (cases.length > 1 && !deterministic(f) && !accepted) {
        say(t(`"${slug}" already happened (${cases.filter((x) => x !== f).map((x) => x.id).join(', ')}) and its control is still text. Climb the ladder (09 §2): lint, script, hook or test. If none fits, the human accepts it in "Approved by / date".`,
          `«${slug}» ya pasó (${cases.filter((x) => x !== f).map((x) => x.id).join(', ')}) y su control sigue siendo texto. Sube de nivel (09 §2): lint, script, hook o prueba. Si ninguno sirve, el humano lo acepta en «Aprobado por / fecha».`));
      }
    }
  }
  if (problems.length) {
    console.log(t(`FAIL [lessons] docs/records/${id}.md, ${problems.length} to complete:`, `FAIL [lessons] docs/records/${id}.md, faltan ${problems.length}:`));
    for (const p of problems) console.log(`  ${p}`);
    process.exit(1);
  }
  console.log(t(`Lessons of ${id}: OK (${mine.length} failures).`, `Lecciones de ${id}: OK (${mine.length} fallos).`));
} else if (cmd === 'report') {
  const lines = [], holding = [];
  for (const [slug, cases] of [...groups].sort((a, b) => b[1].length - a[1].length)) {
    const applied = last(cases, 'applied'), rejected = last(cases, 'rejected'), verified = last(cases, 'verified') ?? cases.find((f) => !blank(f.verified));   // the field, before 2.26.0
    const newest = cases.map((f) => f.date.slice(0, 10)).sort().at(-1), items = new Set(cases.map((f) => f.item)).size;
    const best = cases.filter(deterministic).at(-1) ?? cases.at(-1), aes = /\[aes\]/.test(best.control ?? '');
    const head = `${slug} — ${cases.length} ${t('times', 'veces')}, ${items} ${t(items > 1 ? 'items' : 'item', items > 1 ? 'ítems' : 'ítem')}`;
    if (applied && newest > applied.date.slice(0, 10)) lines.push([head, t(`It came back after its control (${short(applied.evidence, 60)}). Decide: a stronger one.`, `Volvió después de su control (${short(applied.evidence, 60)}). Decidir: uno más fuerte.`)]);
    else if (applied && !verified) holding.push(`${slug} (${closesAfter(applied.date, cases)})`);
    else if (cases.length > 1 && !applied && !verified && !rejected && !last(cases, 'approved')) {
      lines.push([head, deterministic(best)
        ? t(`Never applied: ${short(best.control)}. Decide: ${aes ? 'take it to AES' : 'apply it'} or reject it.`, `Sin aplicar: ${short(best.control)}. Decidir: ${aes ? 'llevarlo a AES' : 'aplicarlo'} o rechazarlo.`)
        : t(`Only text so far: ${short(best.control)}. Decide: which check replaces it.`, `Hasta ahora solo texto: ${short(best.control)}. Decidir: qué comprobación lo reemplaza.`)]);
    }
  }
  const rules = new Map();
  for (const b of blocks) { const r = rules.get(b.rule) ?? { n: 0, items: new Set() }; r.n += b.n; r.items.add(b.item); rules.set(b.rule, r); }
  for (const [rule, r] of [...rules].sort((a, b) => b[1].items.size - a[1].items.size)) {
    if (r.items.size >= 3) lines.push([`hook ${rule} — ${r.n} ${t('refusals', 'rechazos')}, ${r.items.size} ${t('items', 'ítems')}`,
      t('The same attempt every time. Decide: make the allowed way the easy one, or relax the rule.', 'El mismo intento cada vez. Decidir: que el camino permitido sea el fácil, o aflojar la regla.')]);
  }
  const loose = failures.filter((f) => !slugOf(f)).length;
  if (lines.length) {
    console.log(t(`Lessons waiting for a decision (${lines.length}):`, `Lecciones que esperan una decisión (${lines.length}):`));
    for (const [head, what] of lines.slice(0, 5)) console.log(`- ${head}\n    ${what}`);
    if (lines.length > 5) console.log(t(`  … ${lines.length - 5} more`, `  … ${lines.length - 5} más`));
  } else console.log(t('No lesson waits for a decision.', 'Ninguna lección espera una decisión.'));
  if (holding.length) console.log(t(`Applied, and items closed since without it happening again: ${holding.join(', ')}.`, `Aplicadas, e ítems cerrados desde entonces sin que se repita: ${holding.join(', ')}.`));
  if (loose) console.log(t(`${loose} older failures have no pattern, so they do not count here.`, `${loose} fallos anteriores no tienen patrón, así que aquí no cuentan.`));
} else {
  console.error('Usage: aes-lessons.mjs report|patterns|similar <text>|known <slug>|event <FL-ID> <event> <where> [<proof>]|check <ID>');
  process.exit(2);
}
