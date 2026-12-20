#!/usr/bin/env node
// AES — Summary of an Open Code Review run in CI (standard/05 §7.1), layer L3.
//
// Reads the JSON of `ocr review --format json` and:
//   - prints a GitHub annotation per finding (error: critical/high, warning: medium, notice: low),
//     so they appear on the PR's diff;
//   - writes the Markdown summary (the PR comment and the job summary) to <summary.md>;
//   - prints "critical=<n> high=<n> medium=<n> low=<n> build=<n>" on its last line.
// The severity is the reviewer model's claim, not a fact: the orchestrator confirms each
// finding and classifies it with 02 §9.3. Only a critical one fails CI (ocr-review.sh decides).
// A critical finding that only claims the code does not build (build=<n>, 2.22.0) never fails it: the build
// is a required check of its own and decides that with a compiler, not a model (a project's PR #64: a
// "does not compile, E0716" on a commit whose build passed).
//
// Usage: node ci/ocr-report.mjs <review.json> <summary.md> [<marker>]
import { readFileSync, writeFileSync } from 'node:fs';

const [input, output, marker = '<!-- aes-ocr-review -->'] = process.argv.slice(2);
if (!input || !output) {
  console.error('Usage: node ci/ocr-report.mjs <review.json> <summary.md> [<marker>]');
  process.exit(2);
}

const ORDER = ['critical', 'high', 'medium', 'low', 'unknown'];
const run = JSON.parse(readFileSync(input, 'utf8'));
const comments = Array.isArray(run.comments) ? run.comments : [];
const sev = (c) => (ORDER.includes(String(c.severity).toLowerCase()) ? String(c.severity).toLowerCase() : 'unknown');
const count = Object.fromEntries(ORDER.map((s) => [s, 0]));
for (const c of comments) count[sev(c)]++;
// "It does not compile / build", a compiler's error code (rustc E0716, tsc TS2345, C# CS0103), in English or Spanish.
const BUILD_RE = /\b(does ?n[o']t|do ?n[o']t|will ?n[o']t|won't|cannot|can't|would ?n[o']t|fails? to|failing to) (compile|build)\b|\b(compil(e|ation|er)|build) (error|failure|fails)\b|\bno compila\b|\berror(es)? de compilaci[oó]n\b|\b(E0\d{3}|TS\d{4}|CS\d{4})\b/i;
const isBuildClaim = (c) => sev(c) === 'critical' && BUILD_RE.test(`${c.content || ''} ${c.title || ''}`);
const build = comments.filter(isBuildClaim).length;

// One-line text for annotations: GitHub cuts them at a newline and needs %, \r and \n escaped.
const esc = (s) => String(s).replace(/%/g, '%25').replace(/\r/g, '%0D').replace(/\n/g, '%0A');
const level = { critical: 'error', high: 'error', medium: 'warning', low: 'notice', unknown: 'notice' };
for (const c of comments) {
  const s = sev(c);
  if (isBuildClaim(c)) {   // a warning, not an error: the build decides
    const where = c.path ? `file=${c.path}${c.start_line ? `,line=${c.start_line}` : ''},` : '';
    console.log(`::warning ${where}title=OCR critical, a build claim (the build decides)::${esc(c.content || '')}`);
    continue;
  }
  const where = c.path ? `file=${c.path}${c.start_line ? `,line=${c.start_line}` : ''}${c.end_line ? `,endLine=${c.end_line}` : ''},` : '';
  console.log(`::${level[s]} ${where}title=OCR ${s}${c.category ? ` (${c.category})` : ''}::${esc(c.content || '')}`);
}

const firstLine = (s) => String(s || '').split('\n')[0].slice(0, 300);
const rows = [...comments]
  .sort((a, b) => ORDER.indexOf(sev(a)) - ORDER.indexOf(sev(b)))
  .map((c, i) => `| R-${i + 1} | ${sev(c)} | ${c.category || ''} | \`${c.path || ''}${c.start_line ? `:${c.start_line}` : ''}\` | ${firstLine(c.content).replace(/\|/g, '\\|')} |`);

const s = run.summary || {};
// In the project's language (AES_LANG, set by the workflow from .claude/aes.env), like everything the human reads.
const es = process.env.AES_LANG === 'es';
const T = es
  ? { title: '### AES · segunda revisión (Open Code Review)', model: 'Modelo', status: 'estado', files: 'archivos revisados', time: 'tiempo',
      sev: ['Crítica', 'Alta', 'Media', 'Baja', 'sin severidad'],
      note: 'Cada hallazgo es lo que afirma el modelo revisor. El orquestador lo confirma con evidencia o lo descarta con un motivo, y lo clasifica según AES 02 §9.3. Uno **crítico** nuevo hace fallar la CI hasta que se corrige o el humano lo descarta con `aes:review-dismissed`.',
      head: '| ID | Severidad | Categoría | Dónde | Hallazgo |', none: 'Sin hallazgos.', warn: 'aviso(s)', partial: 'puede que parte del diff no se haya revisado.', st: 'Estado' }
  : { title: '### AES · second review (Open Code Review)', model: 'Model', status: 'status', files: 'files reviewed', time: 'time',
      sev: ['Critical', 'High', 'Medium', 'Low', 'no severity'],
      note: 'Each finding is the reviewer model\'s claim. The orchestrator confirms it with evidence or discards it with a reason, and classifies it by AES 02 §9.3. A new **critical** one fails CI until it is fixed or the human dismisses it with `aes:review-dismissed`.',
      head: '| ID | Severity | Category | Where | Finding |', none: 'No findings.', warn: 'warning(s)', partial: 'part of the diff may not have been reviewed.', st: 'Status' };
const lines = [
  marker,
  T.title,
  '',
  `${T.model}: \`${run.llm?.provider ? `${run.llm.provider}/` : ''}${run.llm?.model || '?'}\` · ${T.status}: \`${run.status || '?'}\` · ${T.files}: ${s.files_reviewed ?? 0} · tokens: ${s.total_tokens ?? '?'} · ${T.time}: ${s.elapsed ?? '?'}`,
  '',
  `**${T.sev[0]} ${count.critical} · ${T.sev[1]} ${count.high} · ${T.sev[2]} ${count.medium} · ${T.sev[3]} ${count.low}**${count.unknown ? ` · ${T.sev[4]} ${count.unknown}` : ''}`,
  '',
  T.note,
];
if (build) lines.push('', es
  ? `${build} hallazgo(s) crítico(s) solo afirman que el código no compila: eso lo decide el build (un check requerido), no la revisión, y no hacen fallar la CI.`
  : `${build} critical finding(s) only claim that the code does not build: the build decides that (a required check), not the review, and they do not fail CI.`);
if (rows.length) lines.push('', T.head, '|---|---|---|---|---|', ...rows);
else lines.push('', run.message || T.none);
if (['partial', 'completed_with_errors', 'completed_with_warnings'].includes(run.status) || (Array.isArray(run.warnings) && run.warnings.length)) {
  lines.push('', `${T.st} \`${run.status}\`${run.warnings?.length ? `, ${run.warnings.length} ${T.warn}` : ''}: ${T.partial}`);
}
writeFileSync(output, lines.join('\n') + '\n');
console.log(`critical=${count.critical} high=${count.high} medium=${count.medium} low=${count.low} build=${build}`);
