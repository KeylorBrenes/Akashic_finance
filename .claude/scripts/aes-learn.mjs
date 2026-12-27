#!/usr/bin/env node
// AES — The project's own skills (2.26.0, standard/09 §8): a procedure someone had to work out, written once, tried
// from start to end by a role that did not know it, and approved by the human (the merge of its spec/ PR).
// They live in .claude/skills/<name>/SKILL.md, in the repository, beside AES's (aes-*), which an update overwrites;
// a project's own are never touched by it. Third-party ones do not go here (aes-skills.sh, 06 §6.2).
//
//   node .claude/scripts/aes-learn.mjs list                       name and when to use it (roles have no Skill tool: they read the file)
//   node .claude/scripts/aes-learn.mjs new <name> "<Use it when…>"  the file to fill in
//   node .claude/scripts/aes-learn.mjs tried <name> "<who, on what, result>"   after a whole clean run; it is asked again if the skill changes
//   node .claude/scripts/aes-learn.mjs check                      what is missing, or no longer true (the pre-push and aes-doctor.sh run it)
//   node .claude/scripts/aes-learn.mjs sync                       copies them to .agents/skills, where Codex reads them (tried does it too)
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';

try { process.chdir(execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim()); } catch { /* here */ }
const DIR = '.claude/skills', CODEX = '.agents/skills', LOCK = 'docs/aes/skills.lock', MAX_WORDS = 900;
const text = (p) => (existsSync(p) ? readFileSync(p, 'utf8').replace(/\r/g, '') : '');
const es = /^AES_LANG=["']?es/m.test(text('.claude/aes.env'));
const [cmd, name = '', value = ''] = process.argv.slice(2);
const usage = () => { console.error('Usage: aes-learn.mjs list | new <name> "<Use it when…>" | tried <name> "<who, on what, result>" | check | sync'); process.exit(2); };

const thirdParty = new Set(text(LOCK).split('\n').filter((l) => l.trim() && !l.startsWith('#')).map((l) => l.split(/\s+/)[0]));
const names = (dir) => (existsSync(dir) ? readdirSync(dir, { withFileTypes: true }).filter((d) => d.isDirectory() && !d.name.startsWith('aes-') && !thirdParty.has(d.name)).map((d) => d.name).sort() : []);
const file = (n) => `${DIR}/${n}/SKILL.md`;
const TRIED = /^- \*\*(?:Tried|Probada):\*\*.*$/m;
const sum = (body) => createHash('sha256').update(body.replace(TRIED, '')).digest('hex').slice(0, 10);
const field = (body, key) => body.match(/^---\n([\s\S]*?)\n---/)?.[1].match(new RegExp(`^${key}:\\s*(.*)$`, 'm'))?.[1].trim().replace(/^(["'])(.*)\1$/, '$2') ?? '';
const section = (body, re) => body.split(/^##\s+/m).slice(1).find((s) => new RegExp(`^(?:${re})\\b`, 'i').test(s))?.replace(/^.*\n?/, '').trim() ?? '';
const sync = () => {
  if (!existsSync(CODEX)) return;
  for (const n of names(DIR)) { rmSync(`${CODEX}/${n}`, { recursive: true, force: true }); cpSync(`${DIR}/${n}`, `${CODEX}/${n}`, { recursive: true }); }
};

if (cmd === 'list') {
  for (const n of names(DIR)) console.log(`${file(n)} — ${field(text(file(n)), 'description')}`);
} else if (cmd === 'new') {
  if (!/^[a-z0-9]+(-[a-z0-9]+)+$/.test(name) || !value.trim()) usage();
  if (name.startsWith('aes-') || thirdParty.has(name)) { console.error(`aes-learn: ${name}: ${name.startsWith('aes-') ? 'the aes-* names belong to AES, and an update would overwrite it' : 'a third-party skill has that name'}.`); process.exit(1); }
  if (existsSync(file(name))) { console.error(`aes-learn: ${file(name)} already exists: correct it, do not write another.`); process.exit(1); }
  mkdirSync(`${DIR}/${name}`, { recursive: true });
  const head = `---\nname: ${name}\ndescription: ${JSON.stringify(value.trim())}\n---\n\n# ${name}\n\n`;
  writeFileSync(file(name), head + (es
    ? '## Pasos\nTODO: los comandos que se corrieron, en orden, tal como funcionaron. Un paso fijo que se repite es un script: la skill solo lo llama.\n\n## Nunca\nTODO: lo que parece razonable y sale mal, con su porqué.\n\n## Prueba\nTODO: el comando que dice que quedó bien, y lo que responde.\n\n## Origen\n- **Aprendida de:** TODO: FL-…, ítem o fecha\n- **Probada:**\n'
    : '## Steps\nTODO: the commands that were run, in order, as they worked. A fixed step that repeats is a script: the skill only calls it.\n\n## Never\nTODO: what looks reasonable and goes wrong, and why.\n\n## Proof\nTODO: the command that says it went well, and what it answers.\n\n## Origin\n- **Learned from:** TODO: FL-…, item or date\n- **Tried:**\n'));
  console.log(file(name));
} else if (cmd === 'tried') {
  const body = text(file(name));
  if (!body || value.trim().length < 15) usage();
  if (/\bTODO\b/.test(body)) { console.error(`aes-learn: ${file(name)} still has a TODO: it could not have been tried whole.`); process.exit(1); }
  if (!TRIED.test(body)) { console.error(`aes-learn: ${file(name)} has no line "- **Tried:**".`); process.exit(1); }
  const label = body.match(TRIED)[0].match(/Tried|Probada/)[0];
  writeFileSync(file(name), body.replace(TRIED, () => `- **${label}:** ${new Date().toLocaleDateString('sv')}, ${value.trim()} (\`${sum(body)}\`)`));
  sync();
  console.log(`${name}: tried. Its spec/ PR is the human's approval.`);
} else if (cmd === 'sync') {
  sync();
} else if (cmd === 'check') {
  const problems = [];
  for (const n of names(DIR)) {
    const body = text(file(n)), say = (what) => problems.push(`${file(n)}: ${what}`);
    if (!body) { say('the file is missing'); continue; }
    if (field(body, 'name') !== n) say(`its name is "${field(body, 'name')}", not the folder's`);
    if (field(body, 'description').length < 30) say('the description does not say when to use it: that is all an agent sees before opening it');
    const wanted = [['Steps|Pasos', 'Steps'], ['Never|Nunca', 'Never'], ['Proof|Prueba', 'Proof']];
    // A skill the project already had, in another format, is only asked to be findable.
    const ours = TRIED.test(body) || wanted.every(([re]) => section(body, re));
    if (!ours) continue;
    for (const [re, label] of wanted) if (!section(body, re)) say(`"${label}" is empty`);
    if (/\bTODO\b/.test(body)) say('it still has a TODO');
    const words = body.split(/\s+/).length;
    if (words > MAX_WORDS) say(`${words} words (${MAX_WORDS} at most): move the detail to a file beside it, or the fixed steps to a script`);
    for (const p of new Set([...body.matchAll(/(?<![\w/.~$-])((?:[\w.-]+\/)+[\w-][\w.-]*\.\w{1,6})(?![\w/*<{])/g)].map((m) => m[1]))) {
      if (existsSync(p.split('/')[0]) && !existsSync(p)) say(`it names ${p}, which does not exist (any more)`);
    }
    const mark = body.match(TRIED)?.[0].match(/\(`([0-9a-f]{10})`\)\s*$/)?.[1];
    if (!mark) say(`nobody has tried it whole: aes-learn.mjs tried ${n} "<who, on what, result>"`);
    else if (mark !== sum(body)) say('it changed after it was last tried: run it again and record it (tried)');
    if (existsSync(CODEX) && text(`${CODEX}/${n}/SKILL.md`) !== body) say(`its copy in ${CODEX} is different: aes-learn.mjs sync`);
  }
  if (problems.length) { console.log('FAIL [skills]'); for (const p of problems) console.log(`  - ${p}`); process.exit(1); }
  console.log(`The project's own skills: OK (${names(DIR).length}).`);
} else usage();
