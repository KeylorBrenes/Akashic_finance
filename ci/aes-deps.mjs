#!/usr/bin/env node
// AES — Are a task's dependency changes the ones the human already approved? (2.26.0, standard/06 §8). Run by aes-guard.sh.
//
// 12 of 31 tasks of two projects stopped for the label aes:deps-approved, and none was refused.
// Now they are declared in the item's file, which only the human approves (specs/<ID>/<ID>.md, never a TASK file):
//     - **New dependencies:** rpassword 7 (hidden password), keyring 3 (the system's keychain)
// Separated by commas; the version is optional, and with one another version is not covered.
// No label is needed when every change of the manifests is a package that is declared there, or one the project already
// uses directly with the same version. The label is still needed for anything else: a package nobody declared, another
// version, a source that is not the usual registry, a lockfile that changes alone, or a file this cannot read.
//
// Usage: node aes-deps.mjs [--json] <base> <head> <item file in base>...   (the changed dependency files on stdin, one per line)
// Exit 0: covered, and it prints by what. Exit 1: it is not, and it prints each reason. With --json (aes-vet.mjs and
// aes-flow.sh read it): the direct packages, what each one is to the project, and the reasons that are not about a package.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

const json_ = process.argv[2] === '--json';
const [base, head, ...items] = process.argv.slice(json_ ? 3 : 2);
const files = readFileSync(0, 'utf8').split('\n').map((l) => l.trim()).filter(Boolean);
if (!base || !head) { console.error('Usage: aes-deps.mjs <base> <head> <item file>... < files'); process.exit(2); }
const git = (...a) => { try { return execFileSync('git', a, { encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] }); } catch { return null; } };
const show = (ref, f) => git('show', `${ref}:${f}`)?.replace(/\r/g, '') ?? null;

// What the human approved: the field and the list below it, if it has one.
const declared = items.map((f) => show(base, f) ?? '').map((text) => {
  const lines = text.split('\n'), at = lines.findIndex((l) => /^\s*[-*]?\s*\*\*(New dependencies|Dependencias nuevas):?\*\*/i.test(l));
  if (at < 0) return '';
  const more = lines.slice(at + 1), end = more.findIndex((l) => !/^\s+\S/.test(l));
  return [lines[at].replace(/^.*?\*\*[^*]*\*\*:?/, ''), ...more.slice(0, end < 0 ? more.length : end)].join('\n');
}).join('\n');
// Each entry is a name and, if they gave it, a version. What is in brackets explains it, and declares nothing.
const approved = new Map();
for (const entry of declared.replace(/\([^)]*\)|\[[^\]]*\]/g, ' ').split(/[,;\n]|\s\/\s|\s(?:and|y)\s/)) {
  const m = entry.replace(/[`*"']/g, ' ').trim().replace(/^-\s+/, '').match(/^(@?[\w./-]+)(?:\s*(?:[=@^~]|>=)*\s*v?(\d[\w.+-]*))?/);
  if (m && !/^(none|ninguna|ninguno)$/i.test(m[1])) approved.set(m[1].toLowerCase(), m[2] ?? '');
}
// "7" covers 7.1 and 7.0.3, not 70 nor 8. Without a version, any.
const isDeclared = (name, v) => {
  const want = approved.get(name.toLowerCase());
  return want !== undefined && (want === '' || `${v.replace(/^[^\d]*/, '')}.`.startsWith(`${want}.`));
};
// Another package under a name they know.
const ALIAS = /\bpackage\s*=|^"?npm:/;

const LOCK = /(\.lock|-lock\.json|-lock\.yaml|\.sum|\.lockb?|packages\.lock\.json|npm-shrinkwrap\.json|\.resolved|\.lockfile)$/;
const ELSEWHERE = /\bgit\b\s*=|git\+|\bgithub:|https?:|\bregistry\s*=|\burl\s*=|\btarball\b/i;

// Each reader gives the direct dependencies (name → what the manifest asks for) and the rest of the file.
function toml(text, isDeps) {   // isDeps(section): true, the name of the package a section is about, or false
  const deps = new Map(), rest = [], closed = (t) => (t.match(/[[{]/g) ?? []).length <= (t.match(/[\]}]/g) ?? []).length;
  let section = '', name = '';   // name: a dependency whose value goes on in the next line
  for (const raw of text.split('\n')) {
    const line = raw.replace(/\s+#.*$/, '').trim();
    if (!line || line.startsWith('#')) continue;
    if (name) { deps.set(name, `${deps.get(name)} ${line}`); if (closed(deps.get(name))) name = ''; continue; }
    const s = line.match(/^\[+\s*([^\]]+?)\s*\]+$/);
    if (s) { section = s[1].replace(/["']/g, ''); if (!isDeps(section)) rest.push(line); continue; }
    const about = isDeps(section);
    if (!about) { rest.push(`${section}: ${line}`); continue; }
    if (about !== true) { deps.set(about, `${deps.get(about) ?? ''} ${line}`.trim()); continue; }
    const m = line.match(/^["']?([\w@/-]+)["']?(?:\.(\w+))?\s*=\s*(.*)$/);
    if (!m) return null;
    deps.set(m[1], m[2] ? `${m[2]} = ${m[3]}` : m[3]);
    if (!closed(m[3])) name = m[1];
  }
  return { deps, rest };
}
const cargo = (text) => {
  const r = toml(text, (s) => { const m = s.match(/^(?:target\..+\.|workspace\.)?(?:dev-|build-)?dependencies(?:\.(.+))?$/); return m ? m[1] ?? true : false; });
  // A new crate of the project, or one more test, benchmark, example or binary of it: no package comes in.
  if (r) r.rest = r.rest.filter((l) => !/^(\[\[(test|bench|example|bin)\]\]$|(test|bench|example|bin): )/.test(l) && !/^workspace: ?(members|"|\]|\[)|^workspace: ["']?[\w./*-]+["']?,?$/.test(l));
  return r;
};
function json(text, keys) {
  let o; try { o = JSON.parse(text); } catch { return null; }
  const deps = new Map();
  for (const k of keys) { for (const [n, v] of Object.entries(o[k] ?? {})) deps.set(n, typeof v === 'string' ? v : JSON.stringify(v)); delete o[k]; }
  return { deps, rest: [JSON.stringify(o)] };
}
function lines(text, dep) {   // one dependency per line; dep(line) → [name, spec], or null for the rest
  const deps = new Map(), rest = [];
  for (const raw of text.split('\n')) { const l = raw.trim(); if (!l || /^(#|\/\/)/.test(l)) continue; const d = dep(l); if (d) deps.set(d[0], d[1]); else rest.push(l); }
  return { deps, rest };
}
const READERS = [
  [/(^|\/)Cargo\.toml$/, cargo],
  [/(^|\/)package\.json$/, (t) => json(t, ['dependencies', 'devDependencies', 'optionalDependencies', 'peerDependencies'])],
  [/(^|\/)composer\.json$/, (t) => json(t, ['require', 'require-dev'])],
  [/(^|\/)requirements[^/]*\.txt$/, (t) => lines(t, (l) => { const m = l.match(/^([A-Za-z0-9][\w.-]*)(\[[^\]]*\])?\s*(.*)$/); return m && !/^-/.test(l) ? [m[1], m[3] || '*'] : null; })],
  [/(^|\/)go\.mod$/, (t) => lines(t, (l) => { const m = l.match(/^(?:require\s+)?([\w.-]+\.[\w-]+\/\S+)\s+(v\S+)/); return m && !/^(replace|exclude|module)\b/.test(l) ? [m[1], m[2]] : null; })],
  [/\.(cs|fs|vb)proj$|(^|\/)Directory\.Packages\.props$/, (t) => lines(t, (l) => { const m = l.match(/^<Package(?:Reference|Version)\s+(?:Include|Update)="([^"]+)"(.*)$/); return m ? [m[1], m[2].match(/Version="([^"]+)"/)?.[1] ?? 'inherited'] : null; })],
  [/(^|\/)Gemfile$/, (t) => lines(t, (l) => { const m = l.match(/^gem\s+["']([^"']+)["']\s*,?\s*(.*)$/); return m ? [m[1], m[2] || '*'] : null; })],
];
const read = (file, text) => READERS.find(([re]) => re.test(file))?.[1](text) ?? null;
// Of this same repository: no package comes from outside.
const own = (spec) => /^(workspace:|file:|link:)/.test(spec) || (/\bpath\s*=/.test(spec) && !ELSEWHERE.test(spec));
const inherited = (spec) => /\bworkspace\s*=\s*true/.test(spec) || spec === 'inherited';
const version = (spec) => (spec.match(/version\s*=\s*["']([^"']+)["']/)?.[1] ?? spec).replace(/^["']|["']$/g, '').trim();

// The packages the project already asks for by itself, in any manifest of the base.
const known = new Map();
for (const f of (git('ls-tree', '-r', '--name-only', base) ?? '').split('\n')) {
  if (!READERS.some(([re]) => re.test(f))) continue;
  for (const [n, spec] of read(f, show(base, f) ?? '')?.deps ?? []) known.set(n, (known.get(n) ?? new Set()).add(version(spec)));
}

// Versions the workspace keeps for its crates (Cargo) that no crate takes: nothing comes in for them.
const shared = (t) => toml(t, (s) => { const m = s.match(/^workspace\.dependencies(?:\.(.+))?$/); return m ? m[1] ?? true : false; })?.deps ?? new Map();
const own_ = (t) => toml(t, (s) => { const m = s.match(/^(?:target\..+\.)?(?:dev-|build-)?dependencies(?:\.(.+))?$/); return m ? m[1] ?? true : false; })?.deps ?? new Map();
let taken = null;
const idle = (f, n) => {
  if (!/(^|\/)Cargo\.toml$/.test(f)) return false;
  const text = show(head, f) ?? '';
  if (!shared(text).has(n) || own_(text).has(n)) return false;
  taken ??= new Set((git('ls-tree', '-r', '--name-only', head) ?? '').split('\n').filter((x) => /(^|\/)Cargo\.toml$/.test(x)).flatMap((x) => [...own_(show(head, x) ?? '').keys()]));
  return !taken.has(n);
};
const why = [], covered = [], direct = [], other = [];
const reason = (l) => { why.push(l); other.push(l); };   // not about which package or version: nothing to look up
let manifests = 0;
for (const f of files.filter((x) => !LOCK.test(x))) {
  const now = show(head, f), before = show(base, f);
  if (now === null) { reason(`${f}: deleted`); continue; }
  const a = read(f, now), b = before === null ? { deps: new Map(), rest: [] } : read(f, before);
  if (!a || !b) { reason(`${f}: this cannot tell what it changes`); continue; }
  manifests++;
  const changed = a.rest.filter((l) => !b.rest.includes(l)), gone = b.rest.filter((l) => !a.rest.includes(l));
  if (before !== null && (changed.length || gone.length)) reason(`${f}: it changes more than its dependencies: ${(changed[0] ?? gone[0]).slice(0, 100)}`);
  if (before === null && a.rest.some((l) => /^(patch|source|registries|replace|registry)\b|index-url|find-links|"(pre|post)?install"/i.test(l))) reason(`${f}: it changes where packages come from, or runs something when installing`);
  for (const [n, spec] of a.deps) {
    if (b.deps.get(n) === spec || own(spec)) continue;
    if (inherited(spec)) { if (known.has(n)) covered.push(`${n} (already used)`); continue; }   // its version is judged where it is written
    if (ALIAS.test(spec)) reason(`${f}: ${n} is another package under that name: ${spec.slice(0, 100)}`);
    else if (ELSEWHERE.test(spec)) reason(`${f}: ${n} does not come from the usual registry: ${spec.slice(0, 100)}`);
    else if (known.get(n)?.has(version(spec))) covered.push(`${n} (already used)`);
    else if (isDeclared(n, version(spec))) { covered.push(`${n} ${version(spec)} (declared)`); direct.push({ file: f, name: n, asks: version(spec), declared: true, known: known.has(n), idle: idle(f, n) }); }
    else direct.push({ file: f, name: n, asks: version(spec), declared: false, known: known.has(n), idle: idle(f, n) }), why.push(`${f}: ${n} ${version(spec)} is not declared${approved.get(n.toLowerCase()) ? ` (what was approved is ${n} ${approved.get(n.toLowerCase())})` : ''}${known.has(n) ? ` (the project uses ${[...known.get(n)].join(', ')})` : ''}`);
  }
}
if (!manifests && !why.length) why.push('only lockfiles change: the versions of what the project already used');
// A lockfile may only bring packages from where the project already takes them.
// In npm's and Composer's, a package also has the address where its author takes donations ("funding": {"url": …}): that
// is not where it comes from, and read as such it asked the human for a label over any package of npm (2.26.0).
const LOCKED = [
  [/(^|\/)(package-lock|npm-shrinkwrap)\.json$/, (j) => { const all = (d) => Object.values(d ?? {}).flatMap((p) => [p.resolved, ...all(p.dependencies && !j.packages ? p.dependencies : {})]); return all(j.packages ?? j.dependencies); }],
  [/(^|\/)composer\.lock$/, (j) => [...(j.packages ?? []), ...(j['packages-dev'] ?? [])].map((p) => p.dist?.url ?? p.source?.url)],
];
const hosts = (f, text) => {
  const from = LOCKED.find(([re]) => re.test(f))?.[1];
  let urls = null;
  if (from) try { urls = from(JSON.parse(text)); } catch { /* it cannot be read: every address counts */ }
  urls ??= [...text.matchAll(/(?:resolved|source|url|registry|tarball|remote|git)"?\s*[:=]?\s*"?((?:[a-z]+\+)?[a-z]+:\/\/[^\s"]+)/g)].map((m) => m[1]);
  return new Set(urls.map((u) => u?.match?.(/^(?:[a-z]+\+)?[a-z]+:\/\/[^/\s"]+/)?.[0]).filter(Boolean));
};
const USUAL = /^(registry\+https:\/\/github\.com|(sparse\+)?https:\/\/(index\.crates\.io|registry\.npmjs\.org|registry\.yarnpkg\.com|pypi\.org|files\.pythonhosted\.org|rubygems\.org|api\.nuget\.org|api\.github\.com|packagist\.org))$/;
for (const f of files.filter((x) => LOCK.test(x))) {
  const before = hosts(f, show(base, f) ?? '');
  for (const h of hosts(f, show(head, f) ?? '')) if (!before.has(h) && !USUAL.test(h)) reason(`${f}: packages from ${h}`);
}
if (json_) { console.log(JSON.stringify({ direct, other })); process.exit(0); }
if (why.length) { console.log(why.join('\n')); process.exit(1); }
console.log([...new Set(covered)].join(', ') || 'no package from outside');
