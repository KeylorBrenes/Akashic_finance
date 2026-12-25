// AES — The answers of aes-map.sh, from Graphify's graph and the files. Usage: aes-map.mjs <graph.json|""> <command> <words…>
import { execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const [graphFile, command, ...words] = process.argv.slice(2);
const started = performance.now();
const git = (...args) => {
  try { return execFileSync('git', args, { encoding: 'utf8', maxBuffer: 64 << 20, stdio: ['ignore', 'pipe', 'ignore'] }); }
  catch (error) { if (error.status === 1) return ''; throw error; }   // git grep: nothing found
};
const NOT_CODE = [':!docs', ':!specs', ':!.claude', ':!.agents', ':!.codex', ':!.opencode', ':!.opencodereview', ':!.github', ':!*.md', ':!*.lock', ':!*package-lock.json'];
const MAX = 60;

const texts = new Map();
const linesOf = path => {
  if (!texts.has(path)) texts.set(path, existsSync(path) ? readFileSync(path, 'utf8').split(/\r?\n/) : []);
  return texts.get(path);
};
const indent = line => line.length - line.trimStart().length;
const bare = label => label.replace(/\(.*\)$/, '').replace(/^\./, '');

// Every symbol of the graph that has a place in a file, by file and line.
const symbols = new Map();
if (graphFile) {
  for (const node of JSON.parse(readFileSync(graphFile, 'utf8')).nodes) {
    const line = Number(/^L(\d+)/.exec(node.source_location ?? '')?.[1]);
    if (!node.source_file || !line) continue;
    if (/\.\w+$/.test(node.label) && line === 1 && node.source_file.endsWith(node.label.split('/').pop())) continue;   // the file itself
    const list = symbols.get(node.source_file) ?? symbols.set(node.source_file, []).get(node.source_file);
    if (!list.some(s => s.line === line && s.name === bare(node.label))) list.push({ name: bare(node.label), label: node.label, line });
  }
  for (const list of symbols.values()) list.sort((a, b) => a.line - b.line);
}

// The declaration that starts on a line, on one line and without its body.
function signature(path, line) {
  const lines = linesOf(path);
  let at = line - 1;
  while (/^\s*(#\[|@\w|\/\/|\/\*|\*)/.test(lines[at] ?? '') && at < line + 8) at++;   // attributes and comments above it
  let text = '';
  for (let i = at; i < Math.min(lines.length, at + 16); i++) {
    text += (text && !/[(<[]$/.test(text) ? ' ' : '') + lines[i].trim();
    const open = (text.match(/[([]/g) ?? []).length - (text.match(/[)\]]/g) ?? []).length;
    if (open <= 0 && (/[{;:=]\s*$|[{;]|=>/.test(text) || !lines[i + 1]?.trim().match(/^(->|where\b|[.:?|&+])/))) break;
  }
  text = text.replace(/,\s*\)/g, ')').replace(/\s*(\{.*|;\s*)$/, '').replace(/\s+/g, ' ');
  return text.length > 200 ? text.slice(0, 199) + '…' : text;
}

// The function or type a line is in: the nearest one above it with less indentation.
function container(path, line) {
  const lines = linesOf(path), own = indent(lines[line - 1] ?? '');
  const above = (symbols.get(path) ?? []).filter(s => s.line < line && indent(lines[s.line - 1] ?? '') < own);
  return above.at(-1);
}

function file(given) {
  const path = [process.env.AES_MAP_PREFIX + given, given].find(existsSync);
  if (!path) return [given + ': there is no such file'];
  const lines = linesOf(path), list = symbols.get(path);
  const out = [`${path} (${lines.length} lines)`];
  if (!list) {
    if (graphFile) return [...out, '  The graph has no symbols of it: read it.'];
    const outline = execFileSync('bash', [join(dirname(fileURLToPath(import.meta.url)), 'aes-outline.sh'), 'HEAD', path], { encoding: 'utf8' });
    return [...out, ...outline.split('\n').filter(l => l.startsWith('    '))];
  }
  // Rust's unit tests are at the end of the file: their number is enough.
  const tests = lines.findIndex((l, i) => /^\s*#\[cfg\(test\)\]/.test(l) && /^\s*(pub )?mod \w+/.test(lines[i + 1] ?? '')) + 1;
  const shown = tests ? list.filter(s => s.line < tests) : list;
  for (const s of shown) out.push(`  l.${s.line}  ${' '.repeat(indent(lines[s.line - 1] ?? ''))}${signature(path, s.line)}`);
  if (tests) out.push(`  l.${tests}  tests (${list.length - shown.length} symbols)`);
  return out;
}

function symbol(given) {
  const name = bare(given.split(/::|[.#]/).filter(Boolean).at(-1) ?? given);
  const places = [...symbols].flatMap(([path, list]) => list.filter(s => s.name === name).map(s => ({ path, line: s.line })));
  const declared = new Set(places.map(p => p.path + ':' + p.line));
  const out = places.map(p => {
    const inside = container(p.path, p.line);
    return `${p.path}:${p.line}  ${signature(p.path, p.line)}${inside ? `  [in ${inside.label}]` : ''}`;
  });
  const uses = git('grep', '-nwF', '--untracked', '-I', '-e', name, '--', '.', ...NOT_CODE).split('\n').filter(Boolean)
    .map(l => /^(.+?):(\d+):(.*)$/.exec(l)).filter(Boolean)
    .map(([, path, line, text]) => ({ path, line: Number(line), text: text.trim() }))
    .filter(u => !declared.has(u.path + ':' + u.line));
  if (!out.length && !uses.length) return [`Nothing is called ${name} in the code. Try: aes-map.sh find <words of its name>`];
  if (!out.length) out.push(`${name}: ${graphFile ? 'the graph has no declaration of it (a library, a field, a value)' : 'by text'}`);
  out.push(uses.length ? `Named in ${uses.length} other places:` : 'Named nowhere else in the code.');
  let last;
  for (const u of uses.slice(0, MAX)) {
    if (u.path !== last) out.push('  ' + (last = u.path));
    const inside = container(u.path, u.line);
    out.push(`    l.${u.line}${inside ? ` in ${inside.label}` : ''}: ${u.text.slice(0, 100)}`);
  }
  if (uses.length > MAX) out.push(`  … and ${uses.length - MAX} more: git grep -nw ${name}`);
  return out;
}

const split = text => text.replace(/([a-z\d])([A-Z])/g, '$1 $2').toLowerCase().split(/[^\p{L}\d]+/u).filter(Boolean);
const matches = (word, parts) => parts.some(p => p === word || (word.length > 3 && (p.startsWith(word) || (p.length > 3 && word.startsWith(p)))));
function find(given) {
  const wanted = [...new Set(given.flatMap(split))].filter(w => w.length > 2);
  const all = graphFile ? [...symbols].flatMap(([path, list]) => [{ path, line: 0, name: '' }, ...list.map(s => ({ path, ...s }))])
    : git('ls-files', '--', '.', ...NOT_CODE).split('\n').filter(Boolean).map(path => ({ path, line: 0, name: '' }));
  const ranked = all.map(s => {
    const own = split(s.name), folder = split(s.path);
    const hits = wanted.filter(w => matches(w, own)).length, near = wanted.filter(w => !matches(w, own) && matches(w, folder)).length;
    const test = /(^|\/)tests?\/|[._]test\.|\.spec\./.test(s.path) ? 1 : 0;
    return { ...s, score: hits * 3 + near * 2 - test - own.length / 20, any: hits || (near && !s.line) };
  }).filter(s => s.any).sort((a, b) => b.score - a.score || a.path.localeCompare(b.path) || a.line - b.line);
  if (!ranked.length) return [`No name has any of: ${wanted.join(', ')}. Names may be in the other language of the project, or: git grep -n '<text>'`];
  const out = ranked.slice(0, 20).map(s => s.line ? `${s.path}:${s.line}  ${signature(s.path, s.line)}` : s.path);
  if (ranked.length > 20) out.push(`… and ${ranked.length - 20} more: use other words`);
  return out;
}

const answer = (command === 'find' ? find(words) : words.flatMap(w => ({ file, symbol })[command](w))).join('\n');
console.log(answer);
try {
  const branch = git('rev-parse', '--abbrev-ref', 'HEAD').trim();
  const dir = join(git('rev-parse', '--path-format=absolute', '--git-common-dir').trim(), 'aes-map-uses');
  mkdirSync(dir, { recursive: true });
  const whole = command === 'file' ? words.reduce((n, w) => n + linesOf(existsSync(w) ? w : process.env.AES_MAP_PREFIX + w).join('\n').length, 0) : undefined;
  appendFileSync(join(dir, branch.replace(/[^\w.-]/g, '_') + '.jsonl'),
    JSON.stringify({ branch, command, graph: Boolean(graphFile), chars: answer.length, whole, ms: Math.round(performance.now() - started), timestamp: Date.now() }) + '\n');
} catch { /* a read-only git directory: the answer is what matters */ }
