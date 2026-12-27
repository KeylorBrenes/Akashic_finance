#!/usr/bin/env node
// AES 2.1 — An item's metrics from the records, so the orchestrator does not compute them by hand (09 §6).
//
// It reads what the scripts already record and prints the item's metrics row (and, with --write,
// writes it to the item's record, docs/records/<ID>.md, under "Metrics" (2.10.0; before, a shared table in
// docs/harness-findings.md, where two closes at once conflicted):
//   - OpenCode runs: .aes/runs/<branch>/*.jsonl (duration, model time vs command time, tokens/s) and
//     .aes/costs.csv (tokens and estimated USD per role and model);
//   - CI: with --ci, the durations of the workflow runs of the item's branches (gh run list);
//   - start: --start, or else the first note of the item (.aes/items/<ID>/findings-pending.md); end: now.
// What only the harness or the human knows is passed as arguments: optional overrides, the Claude models per role, FAIL cycles, interventions and blocks.
//
// Usage:
//   node .claude/scripts/aes-metrics.mjs <ID> [--ci] [--write]
//        [--start "YYYY-MM-DD HH:MM"] [--claude "<cost text>"] [--models "<Claude role: model; …>"]
//        [--fail "<text>"] [--interventions "<text>"] [--blocks "<text>"] [--api "<API time>"]
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const args = process.argv.slice(2);
const id = args.find((a) => !a.startsWith('--') && /^[A-Z]{2,4}-\d+$/.test(a));
if (!id) { console.error('Usage: aes-metrics.mjs <ID> [--ci] [--write] [--start …] [--claude …] [--models …] [--fail …] [--interventions …] [--blocks …] [--api …]'); process.exit(2); }
const opt = (name) => { const i = args.indexOf(`--${name}`); return i >= 0 ? (args[i + 1] ?? '') : ''; };
const flag = (name) => args.includes(`--${name}`);

const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
// The run data (.aes/, not in git) lives in the main checkout, also when this runs in a worktree such as
// the close's (2.6.3, aes-todo CH-009); docs/ is written where it runs.
const common = path.resolve(execFileSync('git', ['rev-parse', '--git-common-dir'], { encoding: 'utf8' }).trim());
const main = path.dirname(common);
const read = (p) => { try { return fs.readFileSync(path.isAbsolute(p) ? p : path.join(p.startsWith('.aes/') ? main : root, p), 'utf8'); } catch { return ''; } };
const env = read('.claude/aes.env');
const lang = env.match(/^AES_LANG="?(es|en)/m)?.[1] ?? 'en';
const T = {
  en: { runs: 'OpenCode runs', total: 'Total', model: 'Model', cmds: 'Commands', out: 'Output', tps: 'Model tok/s', ci: 'CI runs', none: '(none)',
        cols: ['Item', 'Start', 'End', 'Actual model per role', 'FAIL cycles', 'Human interventions', 'Blocks (hooks / permissions / classifier)', 'Cost', 'API time', 'Total time'],
        heading: /^##\s+(Metrics per item|M[eé]tricas por elemento)/i, appended: 'Row appended to' },
  es: { runs: 'Corridas de OpenCode', total: 'Total', model: 'Modelo', cmds: 'Comandos', out: 'Salida', tps: 'Tokens/s del modelo', ci: 'Corridas de la CI', none: '(ninguna)',
        cols: ['Elemento', 'Inicio', 'Fin', 'Modelo real por rol', 'Ciclos FAIL', 'Intervenciones humanas', 'Bloqueos (hooks / permisos / clasificador)', 'Costo', 'Tiempo de API', 'Tiempo total'],
        heading: /^##\s+(M[eé]tricas por elemento|Metrics per item)/i, appended: 'Fila agregada a' },
}[lang];
const min = (ms) => `${(ms / 60000).toFixed(1)} min`;
const hm = (ms) => { const m = Math.round(ms / 60000); return m >= 60 ? `${Math.floor(m / 60)} h ${m % 60} min` : `${m} min`; };
const stamp = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')} ${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;

// --- OpenCode runs ---------------------------------------------------------------------------------
const runsDir = path.join(main, '.aes/runs');
const runs = [];
if (fs.existsSync(runsDir)) {
  for (const dir of fs.readdirSync(runsDir)) {
    if (!new RegExp(`(^|-)${id}(-|$)`).test(dir)) continue;
    for (const f of fs.readdirSync(path.join(runsDir, dir)).filter((n) => n.endsWith('.jsonl')).sort()) {
      const ev = fs.readFileSync(path.join(runsDir, dir, f), 'utf8').split('\n')
        .filter((l) => l.startsWith('{')).map((l) => { try { return JSON.parse(l); } catch { return null; } }).filter(Boolean);
      const ts = ev.map((e) => e.timestamp).filter(Number.isFinite);
      if (!ts.length) continue;
      // In OpenCode the tools (shell commands) run inside the step: their time is subtracted, so the
      // model's time and its tokens/s are the model's (2.4; aes-todo CH-002, P6: 15 tok/s became ~350).
      let modelMs = 0, out = 0, open = null, toolMs = 0;
      for (const e of ev) {
        const t = e.part?.state?.time;
        if (e.type === 'tool_use' && Number.isFinite(t?.start) && Number.isFinite(t?.end) && t.end > t.start) toolMs += t.end - t.start;
        if (e.type === 'step_start' && Number.isFinite(e.timestamp)) open = e.timestamp;
        if (e.type === 'step_finish') {
          if (open != null && Number.isFinite(e.timestamp)) modelMs += e.timestamp - open;
          open = null; out += (e.part?.tokens?.output ?? 0) + (e.part?.tokens?.reasoning ?? 0);
        }
      }
      modelMs = Math.max(0, modelMs - toolMs);
      const total = Math.max(...ts) - Math.min(...ts);
      runs.push({ name: `${dir}/${f.replace(/\.jsonl$/, '')}`, first: Math.min(...ts), total, modelMs, out });
    }
  }
}

// --- Costs per role (aes-oc.sh) --------------------------------------------------------------------
const threads = new Map();
const roles = new Map();
let ocUsd = 0;
for (const line of read('.aes/costs.csv').split('\n').slice(1)) {
  const c = line.split(',');
  if (c[1] !== id) continue;
  if (c[4]?.startsWith('codex:') && c[5]) threads.set(c[5], c[0]);
  const key = `${c[3]} ${c[4]}`;
  const r = roles.get(key) ?? { role: c[3], model: c[4], runs: 0, usd: 0 };
  r.runs++; r.usd += Number(c[12]) || 0; ocUsd += Number(c[12]) || 0; roles.set(key, r);
}

// --- CI --------------------------------------------------------------------------------------------
const ci = [];
if (flag('ci')) {
  try {
    const gh = fs.existsSync(path.join(main, '.claude/scripts/agent-gh.sh')) ? ['bash', ['.claude/scripts/agent-gh.sh']] : ['gh', []];
    const outJson = execFileSync(gh[0], [...gh[1], 'run', 'list', '--limit', '200', '--json', 'headBranch,createdAt,updatedAt,conclusion,event'], { cwd: main, encoding: 'utf8' });
    for (const r of JSON.parse(outJson)) {
      if (!new RegExp(`(^|/)${id}(/|-|$)`).test(r.headBranch ?? '')) continue;
      ci.push({ branch: r.headBranch, ms: new Date(r.updatedAt) - new Date(r.createdAt), conclusion: r.conclusion });
    }
  } catch (e) { console.error(`CI: ${String(e.message).split('\n')[0]}`); }
}

// --- Start and end ---------------------------------------------------------------------------------
let start = opt('start');
if (!start) {
  const notes = (read(`.aes/items/${id}/findings-pending.md`) + '\n' + read('.aes/findings-pending.md')).split('\n').filter((l) => l.startsWith('|') && l.includes(id));
  start = notes.map((l) => l.split('|')[1].trim()).filter((s) => /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$/.test(s)).sort()[0] ?? '';
}
if (!start && runs.length) start = stamp(new Date(Math.min(...runs.map((r) => r.first))));
const end = opt("end") || stamp(new Date());
const totalMs = start ? new Date(end) - new Date(start.replace(' ', 'T')) : 0;

// --- Output ----------------------------------------------------------------------------------------
console.log(`${T.runs}:`);
if (!runs.length) console.log(`  ${T.none}`);
for (const r of runs) {
  const tps = r.modelMs > 0 ? Math.round(r.out / (r.modelMs / 1000)) : 0;
  console.log(`  ${r.name}: ${T.total} ${min(r.total)} · ${T.model} ${min(r.modelMs)} · ${T.cmds} ${min(r.total - r.modelMs)} · ${T.out} ${r.out} · ${T.tps} ${tps}`);
}
const ocTotal = runs.reduce((a, r) => a + r.total, 0), ocModel = runs.reduce((a, r) => a + r.modelMs, 0);
if (runs.length) console.log(`  ${T.total}: ${min(ocTotal)} (${T.cmds.toLowerCase()} ${min(ocTotal - ocModel)}, ${T.model.toLowerCase()} ${min(ocModel)})`);
if (flag('ci')) {
  const ciMs = ci.reduce((a, r) => a + r.ms, 0);
  console.log(`${T.ci}: ${ci.length} · ${min(ciMs)}${ci.filter((r) => r.conclusion === 'failure').length ? ` · failure: ${ci.filter((r) => r.conclusion === 'failure').length}` : ''}`);
}

// The harness from the model column: aes-codex.sh records codex:<model> (on a plan: no USD), aes-oc.sh the
// provider/model (2.18.1: Codex roles were shown as "opencode codex:…").
const isCodex = (r) => r.model.startsWith('codex:');
const ocModels = [...roles.values()].map((r) => `${r.role} ${isCodex(r) ? '' : 'opencode '}${r.model} (${r.runs})`).join('; ');
const models = [opt('models'), ocModels].filter(Boolean).join('; ');
const ocRoles = [...roles.values()].filter((r) => !isCodex(r)), cxRoles = [...roles.values()].filter(isCodex);
const ocCost = [ocRoles.length && `OpenCode USD ${ocUsd.toFixed(4)} (${ocRoles.map((r) => `${r.role} ${r.usd.toFixed(4)}`).join('; ')})`,
  cxRoles.length && `Codex: ${lang === 'es' ? 'cuota del plan' : 'plan quota'} (${cxRoles.map((r) => `${r.role} ${r.runs}`).join('; ')})`].filter(Boolean).join(' · ');
// Durations are cumulative operation times. Concurrent worktrees overlap in wall time.
function localEvents(folder) {
  const dir = path.join(common, folder);
  const events = [];
  const belongs = new RegExp(`(^|/)${id}(/|-|$)`);
  if (!fs.existsSync(dir)) return events;
  for (const file of fs.readdirSync(dir).filter(f => f.endsWith('.jsonl'))) {
    for (const line of read(path.join(dir, file)).split('\n')) {
      if (!line) continue;
      try {
        const row = JSON.parse(line);
        if (belongs.test(row.branch) && Number.isFinite(row.ms)) events.push(row);
      } catch { console.warn('Incomplete AES metric skipped'); }
    }
  }
  return events;
}
const reviews = localEvents('aes-reviews');
const {usage} = await import("./aes-usage.mjs");
const automatic = await usage({main,common,id,env,opt,reviews,threads,read});
const cost = [opt("claude") && `Claude ${opt("claude")}`, ocCost, ...automatic.filter(v => !opt("claude") || !v.startsWith("Claude "))].filter(Boolean).join(" · ");
const builds = localEvents('aes-build-metrics');
const duration = rows => (rows.reduce((sum, r) => sum + r.ms, 0) / 1000).toFixed(2) + 's';
const measurements = [];
for (const model of new Set(reviews.map(r => r.model))) {
  const rows = reviews.filter(r => r.model === model);
  const count = mode => rows.filter(r => r.mode === mode).length;
  const attempts = rows.filter(r => ['full', 'incremental'].includes(r.mode));
  const known = attempts.filter(r => Number.isFinite(r.input) && Number.isFinite(r.output));
  const tokens = known.length ? `${known.reduce((n,r) => n+r.input,0)}/${known.reduce((n,r) => n+r.output,0)}` : '?';
  measurements.push(`OCR ${model} full=${count('full')} incremental=${count('incremental')} reuse=${count('reuse')} empty=${count('empty')} errors=${rows.filter(r => !r.ok).length} in/out=${tokens} (${known.length}/${attempts.length}) ${duration(rows)}`);
}
for (const existing of [false, true]) {
  const rows = builds.filter(r => r.existing === existing);
  if (rows.length) measurements.push(`act ${existing ? 'existing' : 'new'}=${rows.length} failed=${rows.filter(r => !r.ok).length} ${duration(rows)}`);
}
const quick = builds.filter(r => r.mode === 'quick');
if (quick.length) measurements.push(`pre-push quick=${quick.length} failed=${quick.filter(r => !r.ok).length} ${duration(quick)}`);
const combined = builds.filter(r => r.peers?.length);
if (combined.length) measurements.push(`combined=${combined.length} failed=${combined.filter(r => !r.ok).length} (included in act)`);
const uses = localEvents('aes-map-uses');
if (uses.length) {
  const files = uses.filter(r => r.command === 'file');
  const sum = key => Math.round(files.reduce((n, r) => n + (r[key] || 0), 0) / 4);
  measurements.push(`code map=${uses.length} (${['file', 'symbol', 'find'].map(c => `${c} ${uses.filter(r => r.command === c).length}`).join(', ')}) files as map/whole=${sum('chars')}/${sum('whole')} tokens`);
}
const waits = new Map();
let waitingMs = 0, blocked = 0;
for (const event of localEvents('aes-coordination')) {
  if (event.waiting) {
    blocked++;
    if (!waits.has(event.branch)) waits.set(event.branch, event.ms);
  } else if (waits.has(event.branch)) {
    waitingMs += Math.max(0, event.ms - waits.get(event.branch));
    waits.delete(event.branch);
  }
}
if (blocked) measurements.push(`preflight deferred=${blocked} until retry=${Math.round(waitingMs / 1000)}s pending=${waits.size}`);
// What the adversarial passes proposed (aes-cases.py --item) and the tests that exist because of them (2.26.0).
try {
  const { passes, cases } = JSON.parse(read(`.aes/items/${id}/cases.json`));
  const git = (...a) => { try { return execFileSync('git', a, { encoding: 'utf8', cwd: root, stdio: ['ignore', 'pipe', 'ignore'] }); } catch { return ''; } };
  const files = git('grep', '-lw', `@${id}`, '--', 'tests/acceptance').split('\n').filter(Boolean);
  const tests = files.reduce((n, f) => n + (read(f).match(/@adversarial\b/g) ?? []).length, 0) + git('ls-files', `specs/${id}/*.adversarial.verify`).split('\n').filter(Boolean).length;
  measurements.push(`adversarial proposed=${passes.join('+')} cases=${cases} tests=${tests}`);
} catch { /* the item had none */ }
const api = [opt('api'), ...measurements, runs.length && `OpenCode ${min(ocTotal)} (${T.model.toLowerCase()} ${min(ocModel)})`, flag('ci') && `CI ${min(ci.reduce((a, r) => a + r.ms, 0))}`].filter(Boolean).join('; ');
// What the hooks refused, counted by them (aes_block, 2.26.0): the rule and how many times.
const refused = new Map();
for (const f of ['blocks.tsv', 'blocks.done.tsv']) for (const l of read(`.aes/items/${id}/${f}`).split('\n')) {
  const rule = l.split('\t')[1]; if (rule) refused.set(rule, (refused.get(rule) ?? 0) + 1);
}
const hooks = refused.size ? `hooks ${[...refused].map(([r, n]) => `${r} ${n}`).join(', ')}` : '';
const refusals = [opt('blocks'), hooks].filter(Boolean).join('; ');
const cells = [id, start || '—', end, models || '—', opt('fail') || '—', opt('interventions') || '—', refusals || '—', cost || '—', api || '—', totalMs ? hm(totalMs) : '—'];
const row = `| ${cells.map((c) => String(c).replace(/\|/g, '\\|')).join(' | ')} |`;
console.log(`\n| ${T.cols.join(' | ')} |\n${row}`);

if (flag('write')) {
  // The item's own record (2.10.0): created if the close had no findings or failures; the section replaced
  // if it is written again.
  const rel = `docs/records/${id}.md`, file = path.join(root, rel);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  let text = fs.existsSync(file) ? fs.readFileSync(file, 'utf8')
    : (lang === 'es' ? `# ${id} — registro\n\nLo que este elemento enseñó sobre el arnés (AES 09). Un archivo por elemento: dos cierres a la vez no se tocan.\n`
                     : `# ${id} — record\n\nWhat this item taught about the harness (AES 09). One file per item: two closes at once never touch each other.\n`);
  const title = lang === 'es' ? 'Métricas' : 'Metrics';
  const section = `## ${title}\n\n| ${T.cols.join(' | ')} |\n|${T.cols.map(() => '---').join('|')}|\n${row}\n`;
  const re = /^## (Métricas|Metricas|Metrics)\n[\s\S]*?(?=^## |(?![\s\S]))/m;
  text = re.test(text) ? text.replace(re, section + '\n') : `${text.replace(/\n*$/, '\n')}\n${section}`;
  fs.writeFileSync(file, text);
  console.log(`${T.appended} ${rel}`);
}
