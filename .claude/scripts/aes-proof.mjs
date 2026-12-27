#!/usr/bin/env node
// AES — The proof each kind of change asks for (2.26.0, standard/05 §11), and whether the verifier's report has it.
//
//   node .claude/scripts/aes-proof.mjs needs <task branch>            what this task's report must show, and why
//   node .claude/scripts/aes-proof.mjs check <task branch> <report>   exit 1 if it is missing (aes-verified.sh runs it,
//                                                                     with --pass: the report must also be a PASS)
//
// The kinds: the task declares them ("**Proof:** ui, data"), and the diff adds what it gives away.
//   ui     what the user sees changed: a screenshot of each screen or state, looked at
//   data   something is written: the stored record read back, and how many rows changed
//   speed  it promises to be faster: the line of aes-measure.py time
//   same   it promises to change nothing: the line of aes-measure.py same
//   budget    it passed its budget and the programmer reviewed it (Budget-Review): whether what stays is needed. With
//             AES_APPROVALS="ends" nobody else looks at it, nor at the next one
//   packages  it brings packages the item's file does not declare: where each one is used, and why nothing here did it
// In the report, one table row per kind: | ui | what was checked | evidence |. A kind that does not apply says so in
// its row: "not applicable: <why>". And a section "Not checked", with "nothing" if nothing was left out.
//
// The project's own signs, as regular expressions in .claude/aes.env: AES_PROOF_UI (paths) and AES_PROOF_DATA (added lines).
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';

const git = (...a) => { try { return execFileSync('git', a, { encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] }); } catch { return ''; } };
const pass = process.argv.includes('--pass');
const [cmd, branch = '', reportPath] = process.argv.slice(2).filter((a) => a !== '--pass');
const task = branch.match(/^(?:origin\/)?task\/([A-Z]+-\d+)\/(TASK-\d+(?:\+TASK-\d+)*)$/);
if (!['needs', 'check'].includes(cmd) || !task || (cmd === 'check' && !reportPath)) {
  console.error('Usage: aes-proof.mjs needs <task/ID/TASK-NNN> | check <task/ID/TASK-NNN> <report.md>');
  process.exit(2);
}
const ref = [branch, `origin/${branch}`].find((r) => git('rev-parse', '-q', '--verify', `${r}^{commit}`)) ?? 'HEAD';
let base = '';
try { base = execFileSync('bash', ['.claude/scripts/aes-base.sh', branch], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { /* origin/dev */ }
base ||= 'origin/dev';
const env = git('show', `${base}:.claude/aes.env`);
const setting = (name, otherwise) => { const v = env.match(new RegExp(`^${name}=(["']?)(.*?)\\1\\s*$`, 'm'))?.[2]; try { return new RegExp(v || otherwise, 'i'); } catch { console.error(`aes-proof: ${name} is not a valid expression; the default is used.`); return new RegExp(otherwise, 'i'); } };
const UI = setting('AES_PROOF_UI', '\\.(css|scss|sass|less|html|svelte|vue|tsx|jsx|razor|cshtml|xaml|blade\\.php|erb|dart)$|(^|[/-])ui/');
// Inside an interface folder, what draws nothing: manifests, notes and the client of the API.
const UNSEEN = /\.(toml|lock|txt|json|ya?ml|map)$|\/(api|clients?)\//i;
const DATA = setting('AES_PROOF_DATA', '\\b(insert\\s+into|update\\s+[\\w."]+\\s+set|delete\\s+from|merge\\s+into)\\b|\\bSaveChanges(Async)?\\(');
const TEST = /(^|\/)(tests?|specs?|__tests__)\/|[._-](test|spec)s?\.|\.md$/;

const why = new Map();
let brought = [];
const need = (kind, reason) => { if (!why.has(kind)) why.set(kind, reason); };
for (const t of task[2].split('+')) {
  const text = git('show', `${base}:specs/${task[1]}/${t}.md`) || git('show', `${ref}:specs/${task[1]}/${t}.md`);
  const line = text.match(/\*\*(?:Proof|Prueba exigida):?\*\*:?\s*(.*)/i)?.[1] ?? '';
  for (const kind of ['ui', 'data', 'speed', 'same']) if (new RegExp(`\\b${kind}\\b`).test(line.split(/—|<!--/)[0])) need(kind, `${t} asks for it`);
}
const files = git('diff', '--name-only', '--no-renames', '--diff-filter=AM', `${base}...${ref}`).split('\n').filter((f) => f && !TEST.test(f));
const seen = files.find((f) => UI.test(f) && !UNSEEN.test(f));
if (seen) need('ui', `it changes ${seen}`);
const written = files.find((f) => {
  // Without the tests that live in the same file (Rust): they write in their own database.
  const inline = git('show', `${ref}:${f}`).split('\n').findIndex((l) => /^\s*#\[cfg\(test\)\]/.test(l));
  let n = 0;
  return git('diff', '-U0', `${base}...${ref}`, '--', f).split('\n').some((l) => {
    const at = l.match(/^@@ -\S+ \+(\d+)/); if (at) { n = Number(at[1]); return false; }
    if (!l.startsWith('+') || l.startsWith('+++')) return false;
    n++;
    return (inline < 0 || n - 1 <= inline) && DATA.test(l.slice(1));
  });
});
if (written) need('data', `it writes data in ${written}`);

if (/^AES_APPROVALS=["']?ends\b/m.test(env)) {
  const tasks = task[2].split('+'), item = `specs/${task[1]}`;
  const run = (cmd, args, more = {}) => { try { return execFileSync(cmd, args, { encoding: 'utf8', stdio: ['pipe', 'pipe', 'ignore'], ...more }); } catch { return ''; } };
  const guard = (...a) => run('bash', ['ci/aes-guard.sh', ...a], { env: { ...process.env, BASE_REF: base, TASK_SCOPE_FILE: tasks.map((t) => `${item}/${t}.scope`).join(' ') } }).trim();
  const [before, after, said] = guard('--review', ref).split('\t');
  if (said) need('budget', `the programmer reviewed it, ${before} lines before and ${after} after: ${said}`);
  const from = git('merge-base', base, ref).trim(), manifests = guard('--deps-changed', from, ref);
  if (manifests && existsSync('ci/aes-deps.mjs')) {
    let direct = []; try { ({ direct } = JSON.parse(run('node', ['ci/aes-deps.mjs', '--json', from, ref, `${item}/${task[1]}.md`], { input: manifests }))); } catch { /* the guard says so */ }
    brought = [...new Set(direct.filter((d) => !d.declared && !d.known).map((d) => d.name))];
    if (brought.length) need('packages', `it brings ${brought.join(', ')}`);
  }
}

const ASK = {
  budget: 'which of the biggest pieces you checked, whether each one is needed, and that no validation, authorization, error handling or test went',
  packages: 'for each one by its name, where it is used and that nothing in the project or the standard library already did it',
  ui: 'a screenshot of each screen or state that changed (its path or link), and what you saw in it',
  data: 'the stored record read back after the action, and how many rows changed',
  speed: 'the result of aes-measure.py time (before, after, range, verdict)',
  same: 'the result of aes-measure.py same',
};
if (cmd === 'needs') {
  if (!why.size) console.log('No special proof: the criteria and the manual test.');
  for (const [kind, reason] of why) console.log(`${kind}: ${ASK[kind]} (${reason})`);
  process.exit(0);
}

const report = existsSync(reportPath) ? readFileSync(reportPath, 'utf8').replace(/\r/g, '') : '';
const problems = [];
if (!report.trim()) problems.push(`the report ${reportPath} does not exist or is empty`);
// "Result: **PASS**", "## Resultado: PASS" or "Estado propuesto: PASS" (the launchers ask for the proposed status).
const verdict = report.match(/\b(?:Result|Resultado|Proposed status|Estado propuesto|Verdict|Veredicto)\b[^\p{L}\d]{0,12}(PASS|FAIL|BLOCKED)\b(?!\s*\/)/iu)?.[1].toUpperCase();
if (pass && report.trim() && !verdict) problems.push('it does not say its result: a line "Result: PASS"');
if (verdict && verdict !== 'PASS') {
  if (!pass) { console.log(`Proof: a ${verdict} does not need it. Say in the report what was not checked.`); process.exit(0); }
  problems.push(`the report's result is ${verdict}, not PASS`);
}
const rows = report.split('\n').filter((l) => /^\s*\|/.test(l)).map((l) => l.trim().replace(/^\||\|$/g, '').split(/(?<!\\)\|/).map((c) => c.trim()));
const GOOD = {
  ui: (text) => [...text.matchAll(/https?:\/\/[^\s)|]+|[^\s`()|]+\.(?:png|jpe?g|webp|gif)/gi)].some(([p]) => /^http/.test(p) || existsSync(p)),
  data: (text) => /\d/.test(text),
  speed: (text) => /\b(FASTER|NO DIFFERENCE|SLOWER)\b/.test(text),
  same: (text) => /\bSAME\b/.test(text),
  budget: (text) => text.length >= 60,
  packages: (text) => brought.every((n) => text.includes(n)) && text.length >= 40,
};
for (const [kind, reason] of why) {
  const row = rows.find((r) => r[0].replace(/[`*]/g, '').trim().toLowerCase() === kind);
  const text = row?.slice(1).join(' | ') ?? '';
  if (/\b(not applicable|no aplica)\s*:\s*\S.{14,}/i.test(text)) continue;
  if (!row) problems.push(`no row "${kind}": ${ASK[kind]} (${reason}), or "not applicable: <why>"`);
  else if (!GOOD[kind](text)) problems.push(`the row "${kind}" has no evidence: ${ASK[kind]}${kind === 'ui' ? '. The file must exist' : ''}`);
}
const lines = report.split('\n');
const at = lines.findIndex((l) => /^\s*(#+|-?\s*\*\*).*\b(not checked|not verified|no comprobad[oa]s?|no verificad[oa]s?|sin comprobar|sin verificar)\b/i.test(l));
const after = at < 0 ? '' : lines[at].replace(/^.*?(checked|verified|comprobad[oa]s?|verificad[oa]s?|comprobar|verificar)[*:\s.]*/i, '') + lines.slice(at + 1, at + 6).join(' ').split(/\s#+\s/)[0];
if (!after.replace(/[\s|*_—-]/g, '')) problems.push('no section "Not checked": what was left out and why, or "nothing"');
if (problems.length) {
  console.log(`FAIL [proof] ${reportPath}:`);
  for (const p of problems) console.log(`  - ${p}`);
  process.exit(1);
}
console.log(`Proof: OK (${why.size ? [...why.keys()].join(', ') : 'no special proof'}).`);
