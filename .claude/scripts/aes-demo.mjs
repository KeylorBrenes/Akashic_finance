#!/usr/bin/env node
// AES — What happened between the contract and the demo (2.26.0, standard/00 §8), for the human who accepts an item.
//
// With AES_APPROVALS="ends" the human does not see each task's PR. This puts in one page what those PRs would have told
// them: what merged and who approved it, what the verifiers found and did not check, the packages that came in, the
// budgets passed, the decisions taken meanwhile and, in a T3, the sensitive code they must read before they accept.
//
// Usage: node .claude/scripts/aes-demo.mjs <ID>     from the main checkout, with dev up to date. It only reads.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname } from 'node:path';

const id = process.argv[2];
if (!/^[A-Z]+-\d+$/.test(id ?? '')) { console.error('Usage: aes-demo.mjs <ID>'); process.exit(2); }
const run = (cmd, args, input) => { try { return execFileSync(cmd, args, { encoding: 'utf8', input, maxBuffer: 1 << 28, stdio: ['pipe', 'pipe', 'ignore'] }); } catch (e) { return e.stdout ?? ''; } };
const git = (...a) => run('git', a).trim();
process.chdir(dirname(git('rev-parse', '--path-format=absolute', '--git-common-dir')) || '.');
const base = 'origin/dev';
const show = (ref, f) => run('git', ['show', `${ref}:${f}`]).replace(/\r/g, '');
const env = show(base, '.claude/aes.env');
const es = /^AES_LANG="?es/m.test(env);
const t = (en, sp) => (es ? sp : en);
const slug = git('remote', 'get-url', 'origin').match(/github\.com[:/]([^/]+\/.+?)(\.git)?$/)?.[1];
const agentGh = '.claude/scripts/agent-gh.sh';
let blind = false;   // GitHub could not be read: say so, never "nothing"
const api = (path) => {
  try { return JSON.parse(existsSync(agentGh) && !process.env.GH_TOKEN ? execFileSync('bash', [agentGh, 'api', path], { encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] }) : execFileSync('gh', ['api', path], { encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] })); } catch { blind = true; return null; }
};

// The item's merges into dev, oldest first: a PR's own merge, or a car of a train (its merge is on the train's side).
const mine = new RegExp(`(?:^|/)(qa|task|spec|fix|hotfix)/${id}(?:[/-]|$)`);
const prs = [];
for (const l of git('log', base, '--merges', '--reverse', '--format=%H%x09%s').split('\n')) {
  const [sha, subject = ''] = l.split('\t');
  const m = subject.match(/^Merge pull request #(\d+) from [^/]+\/(.+)$/) ?? subject.match(/^aes-train: (\S+) \(#(\d+)\)$/);
  if (!m) continue;
  const [n, branch] = subject.startsWith('aes-train') ? [m[2], m[1]] : [m[1], m[2]];
  if (mine.test(branch) && !prs.some((p) => p.n === n)) prs.push({ n, branch, sha });
}
if (!prs.length) { console.error(t(`No PR of ${id} has merged into dev.`, `Ningún PR de ${id} se ha combinado en dev.`)); process.exit(1); }

const FLOW = 'github-actions[bot]';
const budgetOf = (branch, ref) => (branch.match(/TASK-\d+/g) ?? []).reduce((sum, task) => {
  const file = `specs/${id}/${task}.md`, read = (r) => Number(run('bash', ['ci/aes-guard.sh', '--budget', r, file]).trim());
  return sum + (read(base) || read(ref) || 0);   // the close deletes it from dev
}, 0);
const DEPS = new RegExp(readFileSync('ci/aes-guard.sh', 'utf8').match(/^DEPS_RE='(.*)'$/m)?.[1].replace(/\[\[:space:\]\]/g, '\\s') ?? '(^|/)(package\\.json|Cargo\\.toml)$');
const section = (text, re) => {   // the lines under a heading, up to the next one
  const lines = text.split('\n'), at = lines.findIndex((l) => /^\s*(#+|-?\s*\*\*)/.test(l) && re.test(l));
  if (at < 0) return [];
  const end = lines.slice(at + 1).findIndex((l) => /^\s*#+\s/.test(l));
  return [lines[at].replace(/^.*?(checked|verified|comprobad[oa]s?|verificad[oa]s?|findings|hallazgos)[*:\s.]*/i, ''), ...lines.slice(at + 1, end < 0 ? undefined : at + 1 + end)].map((l) => l.trim()).filter((l) => l && !/^\|?[\s|:-]+\|?$/.test(l));
};

const out = [], sensitive = new Set(), notes = { left: [], found: [], deps: [], over: [], plan: [] };
const SENSITIVE = new RegExp(env.match(/^AES_SENSITIVE_RE=(["']?)(.*?)\1\s*$/m)?.[2] || '(^|[/_.-])(auth|login|session|token|password|secret|crypt|permission|role|payment|migration|keyring|credential)', 'i');
out.push(`# ${t('Before you accept', 'Antes de aceptar')} ${id}`, '');
out.push(t(`| PR | What | Approved by | Production lines |`, `| PR | Qué | Quién lo aprobó | Líneas de producción |`), '|---|---|---|---|');
for (const p of prs) {
  const head = `${p.sha}^2`, from = git('merge-base', `${p.sha}^1`, head);
  const reviews = api(`repos/${slug}/pulls/${p.n}/reviews?per_page=100`) ?? [];
  const last = {}; for (const r of reviews) if (r.state !== 'COMMENTED') last[r.user.login] = r.state;
  const by = Object.keys(last).filter((u) => last[u] === 'APPROVED');
  p.human = by.some((u) => u !== FLOW);
  const who = p.human ? by.filter((u) => u !== FLOW).join(', ') : by.length ? t('the flow', 'el flujo') : t('no review: merged by', 'sin revisión: lo combinó') + ` ${api(`repos/${slug}/pulls/${p.n}`)?.merged_by?.login ?? '?'}`;
  const files = git('diff', '--name-only', from, head).split('\n').filter(Boolean);
  let size = '';
  if (p.branch.startsWith('task/')) {
    const prod = Number(run('bash', ['ci/aes-guard.sh', '--count', from, head]).split(' ')[0]) || 0, budget = budgetOf(p.branch, p.sha);
    size = budget ? `${prod} / ${budget}` : `${prod}`;
    // Why nobody asked for it: the programmer's own review, as the guard reads it.
    const review = budget && prod > budget * 1.25 && run('bash', ['-c', `BASE_REF="$0" TASK_SCOPE_FILE="$1" bash ci/aes-guard.sh --review "$2"`, from, (p.branch.match(/TASK-\d+/g) ?? []).map((x) => `specs/${id}/${x}.scope`).join(' '), head]).trim().split('\t')[2];
    if (budget && prod > budget * 1.25) notes.over.push(`#${p.n}: ${prod} ${t('lines, budget', 'líneas, presupuesto')} ${budget}${review ? `. ${review.slice(0, 400)}` : ''}`);
    for (const f of files) if (SENSITIVE.test(f) && !/(^|\/)(tests?|specs?)\//.test(f)) sensitive.add(f);
    const reports = (api(`repos/${slug}/issues/${p.n}/comments?per_page=100`) ?? []).map((c) => (c.body ?? '').replace(/\r/g, '')).filter((b) => /(Result|Resultado|Proposed status|Estado propuesto|Verdict|Veredicto)[^\p{L}\d]{0,12}PASS/iu.test(b));
    const report = reports.at(-1);
    if (!report) notes.left.push(`#${p.n}: ${t('no verifier report on the PR', 'sin informe del verificador en el PR')}`);
    else {
      const left = section(report, /\b(not checked|not verified|no comprobad[oa]s?|no verificad[oa]s?|sin comprobar|sin verificar)\b/i).map((l) => l.replace(/^[-*]\s+/, '')).join(' '); 
      if (left && !/^(nothing|nada|ninguno|none|n\/a)\b\W*$/i.test(left)) notes.left.push(`#${p.n}: ${left.slice(0, 600)}`);
      for (const l of section(report, /\b(findings|hallazgos)\b/i)) if (/^\|\s*\**(F|R|H)-?\d+/i.test(l)) notes.found.push(`#${p.n}: ${l.replace(/^\||\|$/g, '').split(/(?<!\\)\|/).map((c) => c.trim()).filter(Boolean).join(' · ').slice(0, 400)}`);
    }
  }
  // An amendment the human did not approve: what the tasks may touch now that the contract did not say.
  if (p.branch.startsWith('spec/') && !p.human) {
    const wider = files.filter((f) => /\/TASK-[^/]*\.scope$/.test(f)).flatMap((f) => git('diff', '-U0', from, head, '--', f).split('\n').filter((l) => /^\+[^+#\s]/.test(l)).map((l) => `${f.split('/').at(-1).replace('.scope', '')} → ${l.slice(1)}`));
    notes.plan.push(`#${p.n}: ${wider.length ? `${t('may also touch', 'también puede tocar')}: ${wider.slice(0, 12).join(', ')}` : t('the notes of the plan', 'las notas del plan')} (${files.map((f) => f.split('/').at(-1)).slice(0, 6).join(', ')})`);
  }
  const deps = files.filter((f) => DEPS.test(f));
  if (deps.length && !p.branch.startsWith('qa/') && existsSync('ci/aes-deps.mjs')) {
    // The item's file as it is in dev: at the first task's merge base it may not be there (an older branch).
    let direct = [], other = [];
    try { ({ direct, other } = JSON.parse(run('node', ['ci/aes-deps.mjs', '--json', from, head, `specs/${id}/${id}.md`], deps.join('\n')))); } catch { other = [t('its packages could not be read', 'no se pudieron leer sus paquetes')]; }
    // One the contract did not declare: what the orchestrator wrote about it in the PR's description.
    const rows = (api(`repos/${slug}/pulls/${p.n}`)?.body ?? '').split('\n').filter((l) => /^\s*\|/.test(l)).map((l) => l.trim().replace(/^\||\|$/g, '').split(/(?<!\\)\|/).map((c) => c.replace(/`/g, '').trim()));
    for (const d of direct) {
      const row = rows.find((r) => r[0] === d.name || r[0].startsWith(`${d.name}@`) || r[0].startsWith(`${d.name} `));
      notes.deps.push(`#${p.n}: ${d.declared ? `${d.name} ${d.asks} (${t('declared', 'declarado')})` : `${row ? row.join(' · ').slice(0, 400) : `${d.name} ${d.asks}`} (${d.known ? t('another version of one the project uses', 'otra versión de uno que el proyecto ya usa') : t('not in the contract', 'no estaba en el contrato')})`}`);
    }
    notes.deps.push(...other.map((l) => `#${p.n}: ${l}`));
  }
  const title = p.branch.replace(new RegExp(`^(qa|task|spec|fix|hotfix)/${id}[/-]?`), (_, k) => `${k} `);
  out.push(`| [#${p.n}](https://github.com/${slug}/pull/${p.n}) | ${title.trim()} | ${who} | ${size || '—'} |`);
}
const list = (title, rows, none) => out.push('', `## ${title}`, ...(rows.length ? rows.map((r) => `- ${r}`) : [none]));
const nothing = blind ? t('GitHub could not be read: this may be incomplete.', 'No se pudo leer GitHub: esto puede estar incompleto.') : t('Nothing.', 'Nada.');
list(t('What the verifiers did not check', 'Lo que los verificadores no comprobaron'), notes.left, nothing);
list(t('What they found', 'Lo que encontraron'), notes.found, nothing);
const pending = `.aes/items/${id}/decisions-pending.md`;
const decided = existsSync(pending) ? readFileSync(pending, 'utf8').split('\n').filter((l) => /^\|/.test(l) && !/^\|[\s|:-]+\|?$/.test(l)).slice(1).map((l) => l.replace(/^\||\|$/g, '').split(/(?<!\\)\|/).map((c) => c.trim()).filter(Boolean).join(' · ')) : [];
list(t('What was decided meanwhile', 'Lo que se decidió mientras tanto'), decided, t('Nothing noted.', 'Nada anotado.'));
list(t('The plan changed after you approved it', 'El plan cambió después de que lo aprobaste'), notes.plan, t('No.', 'No.'));
list(t('New packages', 'Paquetes nuevos'), [...new Set(notes.deps)], t('None.', 'Ninguno.'));
list(t('Over the budget', 'Pasaron el presupuesto'), notes.over, t('None.', 'Ninguna.'));
const track = show(base, `specs/${id}/${id}.md`).match(/\*\*(?:Track|Vía|Pista):?\*\*:?\s*\W*(T\d)/i)?.[1];
if (track === 'T3' || sensitive.size) {
  out.push('', `## ${t('Sensitive code', 'Código sensible')}${track === 'T3' ? t(': read it before you accept (T3)', ': léelo antes de aceptar (T3)') : ''}`);
  if (!sensitive.size) out.push(t('No file by its name: ask which ones hold the risk of this T3.', 'Ningún archivo por su nombre: pregunta cuáles tienen el riesgo de este T3.'));
  const tasks = prs.filter((p) => p.branch.startsWith('task/'));
  for (const f of sensitive) for (const p of tasks) if (git('diff', '--name-only', `${git('merge-base', `${p.sha}^1`, `${p.sha}^2`)}`, `${p.sha}^2`, '--', f)) out.push(`- \`git diff ${git('merge-base', `${p.sha}^1`, `${p.sha}^2`).slice(0, 12)} ${git('rev-parse', '--short=12', `${p.sha}^2`)} -- ${f}\` (#${p.n})`);
}
console.log(out.join('\n'));
