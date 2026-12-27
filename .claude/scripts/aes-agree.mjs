#!/usr/bin/env node
// AES — Do the instructions and the hooks say the same? (2.26.0, standard/06 §6.3). Every command that a contract, a
// skill or a playbook tells a role to run goes through the real hooks as that role. It is the mistake AES made most:
// the text asks for a command, the hook refuses it, the role ends BLOCKED, and it is only seen in a project.
//
//   node .claude/scripts/aes-agree.mjs [--list] [<file>…]     only the instructions of those files
//
// It checks, for each command:
//   refused      its role's hook lets it through: alone, inside "cd <its worktree>; … ; git status" and with "2>&1 | tail"
//   permission   the other layers too: opencode.json for the OpenCode roles, and that a role aes-claude.sh runs with
//                nobody to approve it gets the hook's own approval (AES_HEADLESS)
//   missing      the script it names exists, and knows the options and the subcommand it is given
// A command the text forbids ("never `git push`") may be refused: the prohibition goes right before it, in the same phrase.
// It reads the project's own files, so it also covers what the project adapted: its agents, its CLAUDE.md, its skills.
// The ways out the hooks themselves give ("Do this instead: ...") are checked by AES's own tests (tests/ci/hooks.sh).
// No model, no network; nothing is run except the hooks. Exit 0 they agree · 1 they do not.
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
process.chdir(root);
const list = process.argv.includes('--list');
const ROLES = ['qa', 'programmer', 'mechanic', 'verifier', 'auditor'];
const read = (f) => readFileSync(f, 'utf8').replace(/\r/g, '');
const files = (dir) => (existsSync(dir) ? readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(join(dir, e.name)) : e.name.endsWith('.md') ? [join(dir, e.name)] : [])) : []);

// Who reads each file. '' is the orchestrator. A skill nobody of AES owns is the project's: any role may follow it.
const SKILL_ROLES = { 'aes-dependencies': ['', 'programmer'], 'aes-debugging': ['programmer', 'mechanic'], 'aes-security-review': ['programmer', 'auditor'] };
const sources = [];
for (const f of ['CLAUDE.md', 'AGENTS.md']) if (existsSync(f)) sources.push({ file: f, roles: [''] });
for (const r of ROLES) if (existsSync(`.claude/agents/${r}.md`)) sources.push({ file: `.claude/agents/${r}.md`, roles: [r] });
for (const f of files('.claude/skills')) {
  const skill = f.split(/[\\/]/)[2];
  sources.push({ file: f, roles: skill.startsWith('aes-') ? SKILL_ROLES[skill] ?? [''] : ['qa', 'programmer', 'verifier'] });
}
for (const f of files('docs/aes')) sources.push({ file: f, roles: [''] });
// What the launchers tell a role: plain text, so only the commands of AES's own scripts are found in it.
for (const f of ['aes-claude.sh', 'aes-codex.sh', 'aes-oc.sh']) if (existsSync(`.claude/scripts/${f}`)) sources.push({ file: `.claude/scripts/${f}`, roles: ['qa', 'programmer', 'verifier'], launcher: true });

const only = process.argv.slice(2).filter((a) => !a.startsWith('--')).map((f) => f.replace(/^\.\//, ''));
for (const f of only) if (!sources.some((s) => s.file === f)) { console.error(`${f} is not a file that tells a role what to run (CLAUDE.md, AGENTS.md, .claude/agents, .claude/skills, docs/aes)`); process.exit(2); }
if (only.length) sources.splice(0, sources.length, ...sources.filter((s) => only.includes(s.file)));

const PROGRAM = /^(?:[A-Z][A-Z_]*=\S+\s+)*(?:bash|node|python3|git|gh|npm|npx|cargo|rm|cp|mv|sed|cd|docker|impeccable)\s+\S/;
const BARE = /^aes-[\w-]+\.(?:sh|mjs|py)\b/;
const FORBIDS = /\b(?:never|not|no|nor|without|instead of|do not|don't|refuses?|refused|forbidden|blocks?|nunca|no uses|sin|en vez de)\b[^.;:`]{0,60}$/i;

/** The command as a role would type it: the placeholders filled in, the shorthand spelled out. */
function concrete(text) {
  let c = text.trim();
  if (BARE.test(c)) { const s = c.match(BARE)[0]; c = `${s.endsWith('.mjs') ? 'node' : s.endsWith('.py') ? 'python3' : 'bash'} .claude/scripts/${c}`; }
  if (!PROGRAM.test(c) || /^(?:bash|node|python3)\s+(?:…|\.\.\.)/.test(c)) return null;
  c = c.replace(/\s+#\s.*$/, '').replace(/\[[^\]]*\]/g, (o) => (/^\[[-<\w |=…"'`]+\]$/.test(o) ? '' : o));
  c = c.replace(/<ID>\/<TASK>/g, 'US-001/TASK-001').replace(/<TASK>/g, 'TASK-001').replace(/<(?:n|N|PR[^>]*|run[^>]*)>/g, '7')
    .replace(/<(?:sha|commit|hash)[^>]*>/g, 'abc1234').replace(/<(?:task )?branch>/g, 'task/US-001/TASK-001').replace(/<base[^>]*>/g, 'origin/dev')
    .replace(/^(rm\s+)<(?:path|file)[^>]*>/, '$1leftover.log').replace(/<(?:path|file)[^>]*>/g, 'src/a.rs').replace(/<ID>/g, 'US-001').replace(/<[\w][^<>\n]*>/g, 'x').replace(/\s*…\s*/g, ' ').trim();
  if (/^(?:[A-Z_]+=\S+\s+)*(?:bash|node|python3)\s/.test(c)) c = c.replace(/([\w-]+)(?:\|[\w-]+)+/g, '$1'); // set|status|sync: the first one
  return c.replace(/\[-[^\]"']*\]/g, '').replace(/\s+\|\s*$/, '').trim();
}

const commands = [];
function add(file, line, roles, text, before) {
  const command = concrete(text);
  if (command) commands.push({ file, line, roles, command, forbidden: FORBIDS.test(before) });
}
for (const { file, roles, launcher } of sources) {
  if (launcher) {
    read(file).split('\n').forEach((l, i) => {
      if (/^\s*#/.test(l) || !/You are the AES|report BLOCKED/.test(l)) return;
      for (const m of l.matchAll(/(?:bash|node|python3) (?:\.claude\/scripts|ci)\/[\w.-]+(?: --?[\w-]+)*/g)) add(file, i + 1, roles, m[0], l.slice(0, m.index));
    });
    continue;
  }
  let fence = false, heredoc = null, template = null;
  read(file).split('\n').forEach((l, i) => {
    if (/^\s*```/.test(l)) { fence = !fence; heredoc = null; return; }
    if (fence) {
      if (heredoc) { heredoc.text += `\n${l.trim()}`; if (l.trim() === heredoc.end) { commands.push({ file, line: heredoc.line, roles, command: heredoc.text, forbidden: false }); heredoc = null; } return; }
      const h = l.match(/<<-?\s*['"]?(\w+)['"]?\s*$/);
      if (h && PROGRAM.test(l.trim())) { heredoc = { end: h[1], text: l.trim(), line: i + 1 }; return; }
      add(file, i + 1, roles, l, ''); return;
    }
    // The delegation templates of aes-cycle: what the orchestrator tells each role.
    const label = l.match(/^\*\*([QPVR])\d\w*\b/);
    if (label) template = { Q: ['qa'], P: ['programmer'], V: ['verifier'], R: ['programmer', 'qa'] }[label[1]];
    else if (template && !/^>|^\s*$/.test(l)) template = null;
    for (const m of l.matchAll(/`([^`]+)`/g)) add(file, i + 1, template && (label || l.startsWith('>')) ? template : roles, m[1], l.slice(0, m.index));
  });
}

const problems = [];
const say = (c, role, kind, what) => problems.push(`${c.file}:${c.line} [${role || 'orchestrator'}] ${kind}: ${c.command.split('\n')[0]}\n      ${what}`);

// missing: the script, its options, its subcommand.
for (const c of commands) {
  const m = c.command.match(/(?:^|\s)(?:bash|node|python3)\s+((?:\.claude\/(?:scripts|hooks)|ci)\/[\w.-]+)([^|;&<]*)/);
  if (!m) continue;
  if (!existsSync(m[1])) { say(c, c.roles[0], 'missing', `${m[1]} does not exist`); continue; }
  const source = read(m[1]), words = m[2].split(/\s--\s/)[0].trim().split(/\s+/).filter(Boolean);
  for (const w of words) if (/^--[a-z]/.test(w) && w !== '--help' && !source.includes(w.split('=')[0])) say(c, c.roles[0], 'missing', `${m[1]} does not know ${w}`);
  if (/^[a-z]{3,}$/.test(words[0] ?? '') && words[0] !== 'x' && !new RegExp(`\\b${words[0]}\\b`).test(source)) say(c, c.roles[0], 'missing', `${m[1]} does not know "${words[0]}"`);
}

// refused: the real hook, as a process per question, a few at a time.
const branch = 'task/US-001/TASK-001', worktree = join(root, '.aes/worktrees', branch.replaceAll('/', '-'));
const approves = existsSync('.claude/scripts/aes-claude.sh') && read('.claude/hooks/bash-guard.sh').includes('AES_HEADLESS');
if (existsSync('.claude/scripts/aes-claude.sh') && !approves) problems.push('.claude/hooks/bash-guard.sh permission: it does not approve what it lets through, so a role that aes-claude.sh runs waits for an approval nobody gives');
function ask(role, command) {
  return new Promise((done) => {
    const p = spawn('bash', ['.claude/hooks/bash-guard.sh'], { env: { ...process.env, AES_ROLE: role, AES_AGREE: '1', AES_HEADLESS: '1' }, stdio: 'pipe' });
    let err = '', out = ''; p.stdout.on('data', (d) => { out += d; }); p.stderr.on('data', (d) => { err += d; });
    p.on('close', (code) => done(code === 2 ? err.trim().split('\n').slice(0, 2).join(' ') || 'refused' : role && approves && !out.includes('"allow"') ? 'run by aes-claude.sh, it would wait for an approval nobody gives' : ''));
    p.stdin.on('error', () => {});
    p.stdin.end(JSON.stringify({ agent_type: role, cwd: root, tool_input: { command } }));
  });
}
const pending = [], seen = new Map();
for (const c of commands) for (const role of c.roles) {
  const key = `${role}\0${c.command}`;
  if (seen.has(key)) continue;
  seen.set(key, c); pending.push({ c, role });
}
async function worker() {
  for (let job = pending.shift(); job; job = pending.shift()) {
    const { c, role } = job, many = c.command.includes('\n');
    const forms = [c.command];
    if (role) forms.push(`cd ${worktree}; ${c.command}${many ? '\n' : '; '}git status --short`);
    if (!many) forms.push(`${c.command} 2>&1 | tail -20`);
    for (const form of forms) { const why = await ask(role, form); if (why && c.forbidden) { c.why = why; break; } if (why) { say(c, role, 'refused', `${form === c.command ? '' : `as "${form.replace(root, '.')}": `}${why}`); break; } }
  }
}
const total = pending.length;
await Promise.all(Array.from({ length: 8 }, worker));

// granted: what the project's permissions.allow gives, and the hooks refuse to every role.
if (existsSync('.claude/settings.json')) {
  for (const rule of JSON.parse(read('.claude/settings.json')).permissions?.allow ?? []) {
    const command = /^Bash\((.+?)(?:[: ]\*)?\)$/.exec(rule)?.[1];
    if (!command || command.includes('*')) continue;
    const answers = await Promise.all(['', 'programmer', 'qa', 'verifier'].map((role) => ask(role, command)));
    if (answers.every(Boolean)) problems.push(`.claude/settings.json allows "${rule}", and the hooks refuse it to every role: ${answers[0]}`);
  }
}

// permission: OpenCode's own rules, where the last pattern that matches decides.
if (existsSync('opencode.json')) {
  const agents = JSON.parse(read('opencode.json')).agent ?? {};
  const matches = (pattern, text) => new RegExp(`^${pattern.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '[\\s\\S]*').replace(/\?/g, '.')}$`).test(text);
  for (const [key, c] of seen) {
    const [role] = key.split('\0'), rules = Object.entries(agents[role]?.permission?.bash ?? {});
    if (c.forbidden || !rules.length) continue;
    const last = rules.filter(([p]) => matches(p, c.command)).pop();
    if (last && last[1] !== 'allow') say(c, role, 'permission', `opencode.json: "${last[0]}": "${last[1]}"`);
  }
}

if (list) for (const [key, c] of seen) console.log(`${c.why ? 'forbidden, and refused' : 'allowed               '} ${(key.split('\0')[0] || 'orchestrator').padEnd(12)} ${c.command.split('\n')[0]}   (${c.file}:${c.line})`);
if (problems.length) { console.log('FAIL [agree] The instructions and the hooks do not say the same:'); for (const p of problems) console.log(`  - ${p}`); }
console.log(`Instructions and hooks: ${total} commands, ${problems.length} that do not agree.`);
process.exit(problems.length ? 1 : 0);
