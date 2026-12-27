#!/usr/bin/env node
// AES — The living feature map (2.26.0, standard/03 §6): how to get to each feature and how to try it, as commands
// that run. docs/feature-map.md stays the index; a feature worth trying again has a card, docs/features/<slug>.md,
// linked from its row. Cards are optional: a project without any changes nothing.
//
//   node .claude/scripts/aes-features.mjs for <branch>        the cards of what this branch touches (QA, the verifier)
//   node .claude/scripts/aes-features.mjs check [<item>]      the cards are complete and still point at real code
//   node .claude/scripts/aes-features.mjs stale               the cards whose code changed since they were last tried
//   node .claude/scripts/aes-features.mjs drive <slug…|--stale|--all> [--mark] [--cards <checkout>]
//        runs the recipe of each card against the servers (just started, so no data is left from another run:
//        aes-servers.sh start [--web]) and says, for each one:
//        clean    everything happened as the card says (--mark writes the commit and the date in it)
//        changed  a step did not: the product changed (correct the card) or it broke (a defect)
//        blocked  it could not be tried (no servers, no driver)
//        --cards: the cards of another checkout (the close's worktree), tried and marked against the servers of this one
//        No model runs: a recipe is fixed steps. Exit 0 clean, 1 changed, 3 blocked.
//
// The card (AES's templates/feature-card.md). In "Driving it", a block with one command per line, only of aes-probe.sh:
//   bash .claude/scripts/aes-probe.sh ui goto /cuentas click "Agregar" expect "Nueva cuenta"     it must expect something
//   a value of several lines: fill "Remitentes" $'a@x.example\nb@x.example'
//   bash .claude/scripts/aes-probe.sh GET /api/accounts   # 200 "alias"                          the status, and a text of the body
//   bash .claude/scripts/aes-probe.sh PUT /api/accounts/{id} --json …   # 200 "alias"           {field}: from the last answer that had it
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const git = (...a) => { try { return execFileSync('git', a, { encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { return ''; } };
const started = process.cwd();
process.chdir(git('rev-parse', '--show-toplevel') || '.');
const DIR = 'docs/features', MAP = 'docs/feature-map.md', PROBE = '.claude/scripts/aes-probe.sh';
const [cmd, ...args] = process.argv.slice(2);
const usage = () => { console.error('Usage: aes-features.mjs for <branch> | check [<item>] | stale | drive <slug…|--stale|--all> [--mark] [--cards <checkout>]'); process.exit(2); };
let from = '';
if (args.includes('--cards')) { const [, dir] = args.splice(args.indexOf('--cards'), 2); if (!dir || !existsSync(dir)) usage(); from = `${resolve(started, dir)}/`; }

/** The words of a command line, or the reason it is not one plain command (nothing here goes through a shell). */
function words(line) {
  const out = []; let word = null, quote = '', i = 0;
  for (; i < line.length; i++) {
    const c = line[i];
    if (quote) {
      if (quote === 'ansi') {
        if (c === "'") quote = '';
        else if (c === '\\') { const n = line[++i] ?? ''; word += { n: '\n', t: '\t' }[n] ?? n; } else word += c;
      } else if (c === quote) quote = '';
      else if (quote === '"' && c === '\\' && '"\\$`'.includes(line[i + 1] ?? '')) word += line[++i];
      else if (quote === '"' && '$`'.includes(c)) return { error: `it uses ${c}` };
      else word += c;
    } else if (c === '$' && line[i + 1] === "'") { quote = 'ansi'; word ??= ''; i++; }  // $'one\ntwo': a value of several lines
    else if (c === '"' || c === "'") { quote = c; word ??= ''; }
    else if (/\s/.test(c)) { if (word !== null) out.push(word); word = null; }
    else if (c === '#' && word === null) break;
    else if (';|&<>$`()\\'.includes(c)) return { error: `it uses ${c}` };
    else word = (word ?? '') + c;
  }
  if (quote) return { error: 'a quote is not closed' };
  if (word !== null) out.push(word);
  return { words: out, note: line.slice(i).replace(/^#+\s*/, '').trim() };
}

/** One step of the recipe: { args, status, text } or { error }. */
function step(line) {
  const { words: w, note, error } = words(line);
  if (error) return { error: `${error}: ${line}` };
  if (w[0] !== 'bash' || w[1] !== PROBE) return { error: `only "bash ${PROBE} …" goes in a recipe: ${line}` };
  const rest = w.slice(2);
  if (rest[0] === 'ui') {
    return rest.some((x) => x === 'expect' || x === 'absent') ? { line, args: rest } : { error: `it expects nothing, so it proves nothing (add expect "<text>"): ${line}` };
  }
  const want = note.match(/^(\d{3})\b\s*(?:"(.*)"|(.*))$/);
  return want ? { line, args: rest, status: want[1], text: want[2] ?? want[3] ?? '' } : { error: `it does not say the status it must answer (# 200 "a text of the body"): ${line}` };
}

/** A field of a JSON object: its own, or else the first one inside it. A list has none: which of its rows would it be? */
function field(value, name) {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return undefined;
  if (['string', 'number'].includes(typeof value[name])) return String(value[name]);
  for (const inner of Object.values(value)) { const found = field(inner, name); if (found !== undefined) return found; }
  return undefined;
}

function read(slug) {
  const path = `${from}${DIR}/${slug}.md`, text = readFileSync(path, 'utf8').replace(/\r/g, '').replace(/<!--[\s\S]*?-->/g, '');
  const field = (re) => text.match(new RegExp(`^\\s*-?\\s*\\*\\*(?:${re}):?\\*\\*:?\\s*(.*)$`, 'mi'))?.[1] ?? '';
  const section = (re) => text.split(/^##\s+/m).slice(1).find((s) => new RegExp(`^(?:${re})`, 'i').test(s))?.replace(/^.*\n?/, '').trim() ?? '';
  const block = section('Driving it|Cómo se prueba').match(/```[^\n]*\n([\s\S]*?)```/)?.[1] ?? '';
  return {
    slug, path, title: text.match(/^#\s+(.+)$/m)?.[1].trim() ?? slug,
    code: [...field('Code|Código').matchAll(/`([^`]+)`/g)].map((m) => m[1]),
    checked: field('Checked on|Comprobada en').match(/\b[0-9a-f]{7,40}\b/)?.[0] ?? '',
    reach: section('How to get to it|Cómo se llega'), gotchas: section('Gotchas|Trampas'),
    steps: block.split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#')).map(step),
  };
}
const cards = existsSync(from + DIR) ? readdirSync(from + DIR).filter((f) => f.endsWith('.md') && f !== 'README.md').sort().map((f) => read(f.slice(0, -3))) : [];
const map = existsSync(MAP) ? readFileSync(MAP, 'utf8').replace(/\r/g, '') : '';
const changedSince = (c) => {
  if (!c.checked || !git('rev-parse', '-q', '--verify', `${c.checked}^{commit}`)) return ['(never tried on a commit of this repository)'];
  return c.code.length ? git('diff', '--name-only', c.checked, 'HEAD', '--', ...c.code).split('\n').filter(Boolean) : [];
};
const some = (list, n = 4) => list.slice(0, n).join(', ') + (list.length > n ? ` and ${list.length - n} more` : '');

if (cmd === 'for') {
  const branch = args[0] ?? usage();
  const ref = [branch, `origin/${branch}`].find((r) => git('rev-parse', '-q', '--verify', `${r}^{commit}`));
  if (!ref) { console.error(`aes-features: ${branch} does not exist.`); process.exit(2); }
  let base = '';
  try { base = execFileSync('bash', ['.claude/scripts/aes-base.sh', branch], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { /* origin/dev */ }
  base ||= 'origin/dev';
  const touched = cards.map((c) => ({ c, files: c.code.length ? git('diff', '--name-only', `${base}...${ref}`, '--', ...c.code).split('\n').filter(Boolean) : [] })).filter((x) => x.files.length);
  for (const { c, files } of touched) console.log(`${c.path} — ${c.title} (it changes ${some(files, 2)})`);
  if (!touched.length) console.log(`No card covers what this branch changes. ${MAP} is the index.`);
} else if (cmd === 'check') {
  const problems = [], hints = [];
  const slugs = new Set(cards.map((c) => c.slug));
  for (const [, slug] of map.matchAll(/\]\((?:\.\/)?features\/([\w.-]+?)\.md\)/g)) if (!slugs.has(slug)) problems.push(`${MAP} links to ${DIR}/${slug}.md, which does not exist`);
  for (const c of cards) {
    const say = (what) => problems.push(`${c.path}: ${what}`);
    if (!map.includes(`features/${c.slug}.md`)) say(`no row of ${MAP} links to it`);
    if (!c.reach) say('"How to get to it" is empty');
    if (!c.gotchas) say('"Gotchas" is empty (write "none known")');
    if (!c.code.length) say('"Code" names no path between backquotes');
    for (const p of c.code) if (!git('ls-files', '--', p)) say(`\`${p}\` matches no file: the feature moved or was removed`);
    if (!c.steps.length) say('"Driving it" has no commands');
    for (const s of c.steps) if (s.error) say(s.error);
    if (!c.checked) say('"Checked on" has no commit: aes-features.mjs drive ' + c.slug + ' --mark');
  }
  for (const c of cards) for (const s of c.steps) if (s.status && s.args.some((a) => /^\/\S*\/\d+(?:[/?]|$)/.test(a))) hints.push(`${c.path}: a fixed id only works on an empty database. If an earlier step creates it, write {id}: ${s.line}`);
  if (args[0]) {
    const rows = map.split('\n').filter((l) => l.startsWith('|') && new RegExp(`\\b${args[0]}\\b`).test(l) && !l.includes('](features/') && !l.includes('](./features/'));
    for (const r of rows) hints.push(`"${r.split('|')[1].trim()}" has no card. If the verifier drove it, its commands are the card (docs/aes/templates/feature-card.md)`);
  }
  if (problems.length) { console.log('FAIL [features]'); for (const p of problems) console.log(`  - ${p}`); }
  for (const h of hints) console.log(`  hint: ${h}`);
  if (problems.length) process.exit(1);
  console.log(`Feature cards: OK (${cards.length}).`);
} else if (cmd === 'stale') {
  const old = cards.map((c) => ({ c, files: changedSince(c) })).filter((x) => x.files.length);
  for (const { c, files } of old) console.log(`${c.slug}: ${some(files)}`);
  console.log(old.length ? `${old.length} of ${cards.length} cards to try again: aes-features.mjs drive --stale --mark` : `Every card was tried on the code as it is (${cards.length}).`);
} else if (cmd === 'drive') {
  const mark = args.includes('--mark'), names = args.filter((a) => !a.startsWith('--'));
  const unknown = names.filter((n) => !cards.some((c) => c.slug === n));
  if (unknown.length) { console.error(`aes-features: no card ${unknown.join(', ')} in ${DIR}/.`); process.exit(2); }
  if (!names.length && !args.includes('--all') && !args.includes('--stale')) usage();
  const chosen = args.includes('--all') ? cards : cards.filter((c) => names.includes(c.slug) || (args.includes('--stale') && changedSince(c).length));
  // A desktop app opens without its servers and shows an error: that is not the product changing.
  const env = existsSync('.claude/aes.env') ? readFileSync('.claude/aes.env', 'utf8') : '';
  if (chosen.length && /^AES_(API|WEB)_CMD=["']?[^"'\s]/m.test(env) && !/running for this worktree:/.test(spawnSync('bash', ['.claude/scripts/aes-servers.sh', 'status'], { encoding: 'utf8' }).stdout)) {
    console.log(`blocked: the servers are not running. First: bash .claude/scripts/aes-servers.sh start [--web]`);
    process.exit(3);
  }
  let worst = 0;
  const end = { clean: 0, changed: 0, blocked: 0 };
  for (const c of chosen) {
    let result = c.steps.length ? 'clean' : 'blocked', why = c.steps.length ? '' : '"Driving it" has no commands';
    const answers = [];  // the newest first
    for (const s of c.steps) {
      if (s.error) { result = 'blocked'; why = s.error; break; }
      let missing = '';
      const real = s.args.map((a) => a.replace(/\{([A-Za-z_]\w*)\}/g, (whole, name) => {
        const found = answers.map((x) => field(x, name)).find((x) => x !== undefined);
        if (found === undefined) missing = whole;
        return found ?? whole;
      }));
      if (missing) { result = 'blocked'; why = `${s.line}\nno earlier answer of this card has ${missing}`; break; }
      const run = spawnSync('bash', [PROBE, ...real], { encoding: 'utf8', maxBuffer: 1 << 26, timeout: 180_000 });
      const out = `${run.stdout ?? ''}${run.stderr ?? ''}`;
      if (run.error || [2, 3, 126, 127].includes(run.status) || (s.status && run.status !== 0)) { result = 'blocked'; why = `${s.line}\n${out.trim().split('\n').slice(-6).join('\n') || run.error?.message}`; break; }
      const got = s.status && out.match(/^HTTP\/\S+ (\d{3})/m)?.[1];
      if (s.status ? got !== s.status || !out.includes(s.text) : run.status !== 0) {
        result = 'changed'; why = `${s.line}\n${s.status && got !== s.status ? `it answered ${got}` : out.trim().split('\n').slice(-8).join('\n')}`; break;
      }
      if (s.status) try { answers.unshift(JSON.parse(out.split(/\r?\n\r?\n/).slice(1).join('\n'))); } catch { /* not JSON */ }
    }
    end[result]++;
    console.log(`${result.padEnd(8)}${c.slug} — ${c.title}${why ? `\n    ${why.replace(/\n/g, '\n    ')}` : ''}`);
    if (result === 'clean' && mark) {
      const now = `\`${git('rev-parse', '--short=10', 'HEAD')}\` (${new Date().toLocaleDateString('sv')})`;
      writeFileSync(c.path, readFileSync(c.path, 'utf8').replace(/^(\s*-?\s*\*\*(?:Checked on|Comprobada en):?\*\*:?).*$/mi, `$1 ${now}`));
    }
    worst = Math.max(worst, { clean: 0, changed: 1, blocked: 3 }[result]);
  }
  console.log(`Cards: ${end.clean} clean, ${end.changed} changed, ${end.blocked} blocked.`);
  process.exit(end.changed ? 1 : worst);
} else usage();
