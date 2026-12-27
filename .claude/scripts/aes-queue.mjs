#!/usr/bin/env node
// AES — The human's queue: the open PRs and what each one waits for (2.7, standard/07 §10).
//
// With your approval as the acceptance and the merge automatic (aes-flow.yml), what can still be forgotten
// is the approval itself, a conflict or a red CI. This lists them, in the order to act on them:
//   conflict          it conflicts with its target: its orchestrator resolves it
//   waits for #N      its "Depends on" PRs are not merged yet (it merges after them by itself)
//   your approval     green (or running) and not approved yet: what only you can do
//   CI red            the check failed: its orchestrator looks at it
//   the flow          a PR the flow approves by itself (AES_APPROVALS="ends", 2.26.0): nothing for you to do
//   verifier          a task without the verifier's PASS yet (aes/verifier): it merges after it
//   merging           approved, automatic merge on: GitHub merges it when green and up to date
// The orchestrator runs it at the start of each session (aes-cycle 0.3) and tells you; aes-queue.yml posts
// it once a day in the issue "AES · queue" when something has waited for you for a day.
//
// Usage: node .claude/scripts/aes-queue.mjs [--markdown] [--stale-hours 24]
//   exit 0; with --markdown, the list as Markdown (for the issue) and, on stderr, how many waited too long.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const git = (...a) => { try { return execFileSync('git', a, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { return ''; } };
const root = dirname(git('rev-parse', '--path-format=absolute', '--git-common-dir')) || process.cwd();
const env = existsSync(join(root, '.claude/aes.env')) ? readFileSync(join(root, '.claude/aes.env'), 'utf8') : '';
const es = /^AES_LANG="?es/m.test(env);
const md = process.argv.includes('--markdown');
const si = process.argv.indexOf('--stale-hours');
const staleHours = si > 0 ? Number(process.argv[si + 1]) : 24;

// The agents' identity when there is one (a token from the app), else the human's gh session.
const agentGh = join(root, '.claude/scripts/agent-gh.sh');
const gh = (args) => (existsSync(agentGh) && !process.env.GH_TOKEN
  ? execFileSync('bash', [agentGh, ...args], { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] })
  : execFileSync('gh', args, { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }));

// REST only (no GraphQL): the pulls, and per PR its reviews and its "aes" check run.
const remote = git('-C', root, 'remote', 'get-url', 'origin');
const slug = (remote.match(/github\.com[:/]([^/]+\/[^/.]+?)(\.git)?$/) || [])[1];
let prs = [];
try {
  if (!slug) throw new Error('no GitHub remote');
  const api = (p) => JSON.parse(gh(['api', p]));
  prs = api(`repos/${slug}/pulls?state=open&per_page=100`).map((p) => {
    const one = api(`repos/${slug}/pulls/${p.number}`);
    const reviews = api(`repos/${slug}/pulls/${p.number}/reviews?per_page=100`);
    const last = {}; for (const r of reviews) if (r.state !== 'COMMENTED' && (r.user.login === 'github-actions[bot]' || ['OWNER', 'MEMBER', 'COLLABORATOR'].includes(r.author_association))) last[r.user.login] = r.state;
    const runs = api(`repos/${slug}/commits/${p.head.sha}/check-runs?check_name=aes&per_page=5`).check_runs || [];
    const verifier = ((api(`repos/${slug}/commits/${p.head.sha}/status`).statuses || []).find((x) => x.context === 'aes/verifier') || {}).state || '';
    return {
      number: p.number, title: p.title, headRefName: p.head.ref, baseRefName: p.base.ref, isDraft: p.draft,
      createdAt: p.created_at, updatedAt: p.updated_at, body: p.body || '', url: p.html_url,
      labels: p.labels.map((l) => ({ name: l.name })), autoMergeRequest: p.auto_merge,
      mergeStateStatus: (one.mergeable_state || '').toUpperCase(),
      reviewDecision: Object.values(last).includes('APPROVED') && !Object.values(last).includes('CHANGES_REQUESTED') ? 'APPROVED' : '',
      statusCheckRollup: runs.slice(0, 1).map((r) => ({ name: 'aes', conclusion: r.conclusion || r.status })), verifier,
    };
  });
} catch {
  console.error(es ? 'aes-queue: no se pudo leer los PR (gh sin sesión o sin red).' : 'aes-queue: the PRs could not be read (gh without a session, or no network).');
  process.exit(0);
}
const open = new Set(prs.map((p) => p.number));
const T = es
  ? { conflict: 'Choca con su rama destino', deps: 'espera a', depsTitle: 'Esperan otro PR', approve: 'Espera tu aprobación', flow: 'Lo aprueba el flujo', red: 'CI en rojo', verifier: 'Espera el PASS del verificador', merging: 'Aprobado, se combina solo', draft: 'Borrador', none: 'No hay PR abiertos.', h: 'h' }
  : { conflict: 'Conflicts with its target', deps: 'waits for', depsTitle: 'Waiting for another PR', approve: 'Waits for your approval', flow: 'The flow approves it', red: 'CI red', verifier: "Waits for the verifier's PASS", merging: 'Approved, merging by itself', draft: 'Draft', none: 'No open PRs.', h: 'h' };

const ci = (p) => {
  const runs = (p.statusCheckRollup || []).filter((c) => (c.name || c.context) === 'aes');
  if (!runs.length) return 'pending';
  const c = runs[0];
  const v = (c.conclusion || c.state || '').toUpperCase();
  if (['SUCCESS', 'NEUTRAL', 'SKIPPED'].includes(v)) return 'green';
  if (['FAILURE', 'ERROR', 'CANCELLED', 'TIMED_OUT', 'ACTION_REQUIRED'].includes(v)) return 'red';
  return 'pending';
};
const deps = (p) => [...new Set((p.body || '').split('\n')
  .filter((l) => /^\s*[-*]?\s*\**(depends on|depende de)\**:/i.test(l))
  .flatMap((l) => [...l.matchAll(/#(\d+)/g)].map((m) => Number(m[1]))))];
const hours = (p) => Math.round((Date.now() - Date.parse(p.updatedAt)) / 36e5);

// Who approves it, asked to the flow itself (ci/aes-flow.sh who): the same rules, not a copy of them.
const ends = /^AES_APPROVALS="?ends/m.test(git('show', 'origin/dev:.claude/aes.env') || env);
const flowSays = (n) => {
  if (!ends) return '';
  try {
    const token = process.env.GH_TOKEN || execFileSync('gh', ['auth', 'token'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
    return execFileSync('bash', ['ci/aes-flow.sh', 'who', String(n)], { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], env: { ...process.env, GITHUB_REPOSITORY: slug, GH_TOKEN: token } }).trim();
  } catch { return ''; }
};

const rows = prs.map((p) => {
  const waiting = deps(p).filter((n) => open.has(n));
  const labels = p.labels.map((l) => l.name);
  let s, why = '';
  if (p.isDraft) s = 'draft';
  else if (labels.includes('aes:conflict') || p.mergeStateStatus === 'DIRTY') s = 'conflict';
  else if (waiting.length) s = 'deps';
  else if (ci(p) === 'red') s = 'red';
  else if (/^task\//.test(p.headRefName) && p.verifier !== 'success') s = p.reviewDecision === 'APPROVED' ? 'verifier' : (p.verifier === 'failure' ? 'red' : 'verifier');
  else if (p.reviewDecision === 'APPROVED' || p.autoMergeRequest) s = 'merging';
  else {
    const who = flowSays(p.number);
    if (who.startsWith('flow')) s = 'flow'; else { s = 'approve'; why = who.replace(/^human: /, ''); }
  }
  return { ...p, s, waiting, why };
});
const order = ['conflict', 'approve', 'red', 'verifier', 'deps', 'flow', 'merging', 'draft'];
// Among those waiting for you: the ones others depend on first, then the oldest.
const needed = new Set(rows.flatMap((r) => r.waiting));
rows.sort((a, b) => order.indexOf(a.s) - order.indexOf(b.s) || needed.has(b.number) - needed.has(a.number) || Date.parse(a.createdAt) - Date.parse(b.createdAt));

if (!rows.length) { console.log(T.none); process.exit(0); }
let stale = 0;
for (const s of order) {
  const g = rows.filter((r) => r.s === s);
  if (!g.length) continue;
  const head = s === 'deps' ? T.depsTitle : T[s];
  console.log(md ? `\n### ${head} (${g.length})` : `${head} (${g.length}):`);
  for (const r of g) {
    const extra = s === 'deps' ? ` — ${T.deps} ${r.waiting.map((n) => `#${n}`).join(', ')}` : (r.why ? ` — ${r.why}` : '');
    const age = `${hours(r)} ${T.h}`;
    if (s === 'approve' && hours(r) >= staleHours) stale++;
    console.log(md ? `- #${r.number} ${r.title}${extra} · ${age}` : `  #${String(r.number).padEnd(4)} ${r.headRefName.padEnd(28)} ${age.padStart(6)}  ${r.title.slice(0, 70)}${extra}`);
  }
}
if (md) console.error(String(stale));
