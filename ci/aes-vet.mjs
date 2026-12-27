#!/usr/bin/env node
// AES — Is a package safe to bring in? (2.26.0, standard/06 §8). Run by aes-guard.sh with AES_APPROVALS="ends".
//
// The human put the label aes:deps-approved on every new package and could not look each one up; CI ran twice for it.
// This looks up every version that comes in, the indirect ones too, in the public advisories (osv.dev) and in the
// registries' data (deps.dev), and sends nothing but public package names and versions. It refuses:
//   a known vulnerability        any, in a package the project asks for; from AES_AUDIT_LEVEL (high) up in an indirect one
//   a malicious release, one its author withdrew, one that is not in the registry
//   a release younger than 7 days (AES_DEPS_MIN_DAYS), 3 in an indirect one: a stolen account is usually found in days.
//                                Unless it is the fix: every older one has a vulnerability that stops it, and it does not
//   a package that is less than 90 days old, or with a licence that binds the project (GPL, AGPL, SSPL...) or none.
//                                Not when the human declared it in the item's file: they saw it
// An abandoned package is a note. With each refusal goes the version that has nothing against it.
// What this cannot know (is it the right package, does the project need it, did something happen this week) the
// orchestrator looks up on the internet: the skill aes-dependencies.
//
// Usage: node aes-vet.mjs <base> <head> <item file in base>...   (the changed dependency files on stdin, one per line)
//        node aes-vet.mjs --look <cargo|npm|pypi|go|nuget|rubygems>:<name>[@<version>]...   before asking for one
// Exit 0: nothing against them. 1: another version or another package is needed. 3: it could not be checked (the
// network). 4: only the human can say (not about a package's version, or something this cannot read).
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const git = (...a) => { try { return execFileSync('git', a, { encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] }); } catch { return null; } };
const show = (ref, f) => git('show', `${ref}:${f}`)?.replace(/\r/g, '') ?? '';
const uniq = (list) => [...new Set(list)];
const DAY = 864e5, NOW = Date.parse(process.env.AES_VET_NOW ?? '') || Date.now();
// OSV's name of each registry; deps.dev's is the key.
const OSV = { cargo: 'crates.io', npm: 'npm', pypi: 'PyPI', go: 'Go', nuget: 'NuGet', rubygems: 'RubyGems' };

// ---------- what a lockfile brings: { name, version, sys, from: 'elsewhere' when it is not the public registry } ----------
const toml = (sys) => (t) => t.split(/^\[\[package\]\]$/m).slice(1).flatMap((b) => {
  const at = (k) => b.match(new RegExp(`^${k}\\s*=\\s*(.*)$`, 'm'))?.[1] ?? '';
  const name = at('name').replace(/"/g, ''), version = at('version').replace(/"/g, ''), source = at('source');
  if (sys === 'cargo' && !source) return [];                                    // a crate of the project
  if (/\b(virtual|editable|directory|path)\s*=/.test(source)) return [];
  const usual = sys === 'cargo' ? /^"(registry\+https:\/\/github\.com\/rust-lang\/crates\.io-index|sparse\+https:\/\/index\.crates\.io\/?)"/ : /^$|pypi\.org/;
  return [{ sys, name, version, ...(!usual.test(source) && { from: source.slice(0, 80) }) }];
});
const NPM = /^https:\/\/registry\.(npmjs|yarnpkg)\.(org|com)\//;
const LOCKS = [
  [/(^|\/)Cargo\.lock$/, toml('cargo')],
  [/(^|\/)(uv|poetry)\.lock$/, toml('pypi')],
  [/(^|\/)(package-lock|npm-shrinkwrap)\.json$/, (t) => Object.entries(JSON.parse(t).packages ?? null).filter(([k, v]) => k.includes('node_modules/') && !v.link)
    .map(([k, v]) => ({ sys: 'npm', name: v.name ?? k.split('node_modules/').at(-1), version: v.version, ...(v.resolved && !NPM.test(v.resolved) && { from: v.resolved.slice(0, 80) }) }))],
  [/(^|\/)pnpm-lock\.yaml$/, (t) => [...(t.split(/^packages:$/m)[1] ?? '').split(/^\w+:$/m)[0].matchAll(/^ {2}['"]?\/?(@?[^@\s'"]+)@([^\s'"(:]+)[^\n]*:\n((?: {4}.*\n?)*)/gm)]
    .map((m) => ({ sys: 'npm', name: m[1], version: m[2], ...(/tarball:|repo:/.test(m[3]) && { from: 'a tarball or a repository' }) }))],
  [/(^|\/)yarn\.lock$/, (t) => t.split(/\n(?=\S)/).flatMap((b) => {
    const name = b.match(/^"?(@?[^@\s",]+)@/)?.[1], version = b.match(/^ {2}"?version"?:? "?([^"\s]+)/m)?.[1];
    const from = b.match(/^ {2}resolved "([^"]+)"/m)?.[1] ?? '', is = b.match(/^ {2}resolution: "(@?[^@"]+)@([^:"]+):/m);
    if (!name || !version || is?.[2] === 'workspace' || version === '0.0.0-use.local') return [];
    return [{ sys: 'npm', name: is?.[1] ?? from.match(/^https:\/\/[^/]+\/((?:@[^/]+\/)?[^/]+)\/-\//)?.[1] ?? name, version, ...(((from && !NPM.test(from)) || (is && is[2] !== 'npm')) && { from: (from || is[2]).slice(0, 80) }) }];
  })],
  [/(^|\/)go\.sum$/, (t) => [...t.matchAll(/^(\S+) (v[^\s/]+) h1:/gm)].map((m) => ({ sys: 'go', name: m[1], version: m[2] }))],
  [/(^|\/)Gemfile\.lock$/, (t) => [...t.matchAll(/^(GEM|GIT|PATH)\n((?: {2}.*\n?)*)/gm)].filter((s) => s[1] !== 'PATH')
    .flatMap((s) => [...s[2].matchAll(/^ {4}(\S+) \(([\d.a-z]+)[^)]*\)$/gm)].map((m) => ({ sys: 'rubygems', name: m[1], version: m[2], ...((s[1] === 'GIT' || !/remote: https:\/\/rubygems\.org/.test(s[2])) && { from: 'not rubygems.org' }) })))],
  [/(^|\/)packages\.lock\.json$/, (t) => Object.values(JSON.parse(t).dependencies ?? null).flatMap((d) => Object.entries(d).filter(([, v]) => v.type !== 'Project').map(([name, v]) => ({ sys: 'nuget', name, version: v.resolved })))],
];
// A manifest that writes the exact version needs no lockfile.
const EXACT = [[/requirements[^/]*\.txt$/, 'pypi', /^==\s*([\w.!+-]+)$/], [/go\.mod$/, 'go', /^(v\S+)$/], [/\.(cs|fs|vb)proj$|Directory\.Packages\.props$/, 'nuget', /^\[?(\d[\w.-]*)\]?$/], [/package\.json$/, 'npm', /^=?(\d+\.\d+\.\d+[\w.-]*)$/], [/Gemfile$/, 'rubygems', /^["']=?\s*(\d[\w.]*)["']$/]];

// ---------- the public services ----------
const recorded = process.env.AES_VET_ANSWERS ? JSON.parse(readFileSync(process.env.AES_VET_ANSWERS, 'utf8')) : null;   // tests: no network
class Unreachable extends Error {}
async function ask(url, body) {   // → the answer, or null when it is not there
  if (recorded) {
    if (recorded.down) throw new Unreachable('the recorded answers');
    if (body) return { results: body.queries.map((q) => { const a = recorded[`${q.package.name}@${q.version}${q.page_token ? '#' : ''}`] ?? []; return { vulns: a.filter((id) => id !== 'more').map((id) => ({ id })), ...(a.includes('more') && { next_page_token: 'x' }) }; }) };
    return recorded[url.replace(/^https:\/\/[^/]+\/v\d\//, '')] ?? null;
  }
  let last = '';
  for (const wait of [0, 1000, 4000]) {
    if (wait) await new Promise((r) => setTimeout(r, wait));
    try {
      const r = await fetch(url, { signal: AbortSignal.timeout(20000), ...(body && { method: 'POST', body: JSON.stringify(body), headers: { 'content-type': 'application/json' } }) });
      if (r.ok) return await r.json();
      if (r.status === 404) return null;
      last = `HTTP ${r.status}`;
    } catch (e) { last = e.cause?.code ?? e.name; }
  }
  throw new Unreachable(`${new URL(url).host} (${last})`);
}
async function each(list, work, at = 24) { const queue = [...list]; await Promise.all(Array.from({ length: at }, async () => { while (queue.length) await work(queue.shift()); })); }
const plain = (p) => (p.sys === 'pypi' ? p.name.toLowerCase().replace(/[._]+/g, '-') : p.sys === 'nuget' ? p.name.toLowerCase() : p.name);
const registry = (p, rest = '') => ask(`https://api.deps.dev/v3/systems/${p.sys}/packages/${encodeURIComponent(plain(p))}${rest}`);
const LEVELS = ['low', 'moderate', 'high', 'critical'];
const details = new Map();
const query = (p) => ({ package: { name: p.sys === 'pypi' ? plain(p) : p.name, ecosystem: OSV[p.sys] }, version: p.sys === 'go' ? p.version.replace(/^v/, '') : p.version });
async function advisories(packages) {   // sets p.bad: [{ ids, level, text, fixed, evil, note }]
  for (const p of packages) p.bad = [];
  for (let i = 0; i < packages.length; i += 500) {
    const some = packages.slice(i, i + 500);
    const r = await ask('https://api.osv.dev/v1/querybatch', { queries: some.map(query) });
    if (r?.results?.length !== some.length) throw new Unreachable('api.osv.dev (an answer that is not complete)');
    some.forEach((p, n) => { p.ids = (r.results[n].vulns ?? []).map((v) => v.id); p.next = r.results[n].next_page_token; });
  }
  // A long answer comes in pages: one that is not read whole is not an answer.
  await each(packages.filter((p) => p.next), async (p) => {
    for (let i = 0; p.next; i++) {
      const r = i < 20 && await ask('https://api.osv.dev/v1/querybatch', { queries: [{ ...query(p), page_token: p.next }] });
      if (!r?.results?.length) throw new Unreachable('api.osv.dev (an answer that is not complete)');
      p.ids.push(...(r.results[0].vulns ?? []).map((v) => v.id)); p.next = r.results[0].next_page_token;
    }
  });
  await each(uniq(packages.flatMap((p) => p.ids)), async (id) => details.set(id, await ask(`https://api.osv.dev/v1/vulns/${id}`) ?? { id }));
  for (const p of packages) {
    for (const id of p.ids) {
      const v = details.get(id);
      if (v.withdrawn) continue;
      const mine = (v.affected ?? []).filter((a) => a.package?.name?.toLowerCase() === p.name.toLowerCase());
      const kind = mine.map((a) => a.database_specific?.informational ?? a.ecosystem_specific?.informational).find(Boolean);
      const evil = /^MAL-/.test(id) || (v.database_specific?.cwe_ids ?? []).includes('CWE-506') || /^(embedded )?malicious (code|package|release|version)|^malware\b/i.test(v.summary ?? '');
      const one = { ids: [id], also: v.aliases ?? [], level: v.database_specific?.severity?.toLowerCase().replace('medium', 'moderate'), text: (v.summary ?? v.details ?? '').split('\n')[0].trim().slice(0, 110), fixed: mine.flatMap((a) => (a.ranges ?? []).flatMap((x) => x.events ?? [])).map((e) => e.fixed).filter(Boolean), evil: Boolean(evil), note: kind };
      // The same problem under two names (GHSA and RUSTSEC): one, with the severity either gives.
      const same = p.bad.find((b) => [...b.ids, ...b.also].some((x) => x === id || one.also.includes(x)));
      if (same) { same.ids.push(id); same.also.push(...one.also); same.level ??= one.level; same.evil ||= evil; same.note &&= kind; same.fixed.push(...one.fixed); }
      else p.bad.push(one);
    }
  }
}
// What stops a package; the rest is a note.
const stops = (b, direct, level) => b.evil || (!/^(unmaintained|notice)$/.test(b.note ?? '') && (direct || !b.level || LEVELS.indexOf(b.level) >= level));
const worst = (list) => { const l = [...list].sort((a, b) => (b.evil - a.evil) || LEVELS.indexOf(b.level) - LEVELS.indexOf(a.level)); return [...l.slice(0, 3).map(said), ...(l.length > 3 ? [`and ${l.length - 3} more`] : [])]; };
const said = (b) => `${uniq(b.ids).join('/')} ${b.evil ? 'MALICIOUS' : b.note ?? b.level ?? 'no severity given'}: ${b.text}${b.fixed.length ? ` (fixed in ${uniq(b.fixed).join(', ')})` : ''}`;
// It binds the project if every licence it offers does. An expression this does not know is said, not judged.
const binds = (l) => /^(A?GPL|SSPL|BUSL|CC-BY-(NC|SA)|non-standard|Elastic)/i.test(l.trim());
const licence = (list) => (!list?.length ? 'no licence' : list.some((x) => x.replace(/[()]/g, ' ').split(/\s+OR\s+/i).every((o) => o.split(/\s+AND\s+/i).some(binds))) ? list.join(', ') : '');
const days = (when) => Math.floor((NOW - (typeof when === 'number' ? when : Date.parse(when))) / DAY);

// The newest version with nothing against it, so that nobody has to look for it: a compatible one if there is.
const line = (v) => v.replace(/^v/, '').match(/^(0\.0\.\d+|0\.\d+|\d+)/)?.[1];
async function suggest(p, minDays, level = 0) {
  const all = ((await registry(p))?.versions ?? []).filter((v) => !v.isDeprecated && v.publishedAt && days(v.publishedAt) >= minDays && !/-|\d(a|b|rc|dev)\d|\.(pre|beta|alpha|rc)/i.test(v.versionKey.version))
    .map((v) => ({ sys: p.sys, name: p.name, version: v.versionKey.version })).sort((a, b) => b.version.localeCompare(a.version, 'en', { numeric: true }));
  const near = p.version ? all.filter((v) => line(v.version) === line(p.version)).slice(0, 12) : [], some = [...near, ...all.filter((v) => !near.includes(v)).slice(0, 12)];
  p.older = some.length;
  if (!some.length) return '';
  await advisories(some);
  return some.find((v) => v.version !== p.version && !v.bad.some((b) => stops(b, p.direct ?? true, level)))?.version ?? '';
}

async function main() {
  const args = process.argv.slice(2), stop = [], notes = [], fine = [];
  if (args[0] === '--look') {
    const list = args.slice(1).map((a) => { const m = a.match(/^(\w+):(@?[^@]+)(?:@(.+))?$/); if (!m || !OSV[m[1]]) { console.error(`Not ${Object.keys(OSV).join('|')}:<name>[@<version>]: ${a}`); process.exit(2); } return { sys: m[1], name: m[2], version: m[3] }; });
    if (!list.length) { console.error('Usage: aes-vet.mjs --look <system>:<name>[@<version>]...'); process.exit(2); }
    let bad = 0;
    for (const p of list) {
      const pkg = await registry(p), all = pkg?.versions ?? [];
      if (!all.length) { console.log(`✗ ${p.name}: not in the registry (${p.sys})`); bad = 1; continue; }
      const free = await suggest(p, 7);
      p.version ??= free || (all.find((v) => v.isDefault) ?? all.at(-1)).versionKey.version;
      const v = await registry(p, `/versions/${encodeURIComponent(p.version)}`), repo = v?.relatedProjects?.find((r) => r.relationType === 'SOURCE_REPO')?.projectKey.id;
      await advisories([p]);
      if (!v) { console.log([`✗ ${p.name} ${p.version}: that version is not in the registry${free ? `; ${free} is, with nothing against it` : ''}`, ...worst(p.bad)].join('\n    ')); bad = 1; continue; }
      const project = repo && await ask(`https://api.deps.dev/v3/projects/${encodeURIComponent(repo)}`), dates = all.map((x) => Date.parse(x.publishedAt)).filter(Boolean);
      if (p.bad.some((b) => stops(b, true, 0)) || v.isDeprecated || licence(v.licenses) || days(v.publishedAt) < 7 || days(Math.min(...dates)) < 90) bad = 1;
      console.log([`${p.bad.some((b) => stops(b, true, 0)) || v.isDeprecated ? '✗' : '·'} ${p.name} ${p.version} (${p.sys})`,
        `released ${days(v.publishedAt)} days ago; the package is ${days(Math.min(...dates))} days old, ${all.length} versions, the last one ${days(Math.max(...dates))} days ago`,
        `licence: ${v.licenses?.join(', ') || 'none'}${licence(v.licenses) ? ' (it binds the project: the human decides)' : ''}`,
        v.isDeprecated ? `withdrawn or deprecated: ${v.deprecatedReason || 'by its author'}` : '',
        ...worst(p.bad), p.bad.length ? '' : 'no known vulnerability',
        free && free !== p.version ? `the newest one with nothing against it: ${free}` : '',
        repo ? `source: https://${repo}${project ? ` (${project.starsCount} stars, OpenSSF score ${project.scorecard?.overallScore ?? 'none'})` : ''}` : 'it names no source repository'].filter(Boolean).join('\n    '));
    }
    process.exit(bad);
  }

  const [base, head, ...items] = args;
  if (!base || !head) { console.error('Usage: aes-vet.mjs <base> <head> <item file>... < files'); process.exit(2); }
  const stdin = readFileSync(0, 'utf8'), files = stdin.split('\n').map((l) => l.trim()).filter(Boolean);
  const { direct, other } = JSON.parse(execFileSync('node', [join(dirname(fileURLToPath(import.meta.url)), 'aes-deps.mjs'), '--json', base, head, ...items], { encoding: 'utf8', input: stdin }));
  const setting = (name, otherwise) => show(base, '.claude/aes.env').match(new RegExp(`^${name}=["']?([\\w]+)`, 'm'))?.[1] ?? otherwise;
  const minDays = Number(setting('AES_DEPS_MIN_DAYS', 7)), level = LEVELS.indexOf(setting('AES_AUDIT_LEVEL', 'high'));

  // The versions that were not in the base's lockfiles.
  const id = (p) => `${p.sys}:${plain(p)}@${p.version}`, come = new Map(), locked = [];
  for (const f of files) {
    const read = LOCKS.find(([re]) => re.test(f))?.[1];
    if (!read) { if (/(\.lock|-lock\.\w+|\.sum|\.lockb?|\.resolved|\.lockfile)$/.test(f)) other.push(`${f}: this cannot read it`); continue; }
    let now, before; try { now = read(show(head, f)); before = new Set(read(show(base, f) || (/json$/.test(f) ? '{"packages":{},"dependencies":{}}' : '')).map(id)); } catch { other.push(`${f}: this cannot read it`); continue; }
    if (!now.length && show(head, f).trim() && !before.size && /yaml$|yarn\.lock$/.test(f)) { other.push(`${f}: this cannot read it`); continue; }
    locked.push(...now);
    for (const p of now) if (!before.has(id(p))) { if (p.from) other.push(`${p.name} ${p.version} does not come from the usual registry: ${p.from}`); else come.set(id(p), p); }
  }
  // Each package the manifests ask for, at the version the lockfile has. The lockfile may not be among the changed files.
  for (const d of direct) {
    const system = [[/Cargo\.toml$/, 'cargo'], ...EXACT].find(([re]) => re.test(d.file))?.[1], at = (l) => l.filter((p) => p.sys === system && plain(p) === plain({ sys: system, name: d.name }));
    let mine = at([...come.values()]);
    if (!mine.length && !(mine = at(locked)).length) for (const f of (git('ls-tree', '-r', '--name-only', head) ?? '').split('\n')) { const read = files.includes(f) ? null : LOCKS.find(([re]) => re.test(f))?.[1]; if (read && !mine.length) try { const more = read(show(head, f)); locked.push(...more); mine = at(more); } catch { /* the next one */ } }
    if (!mine.length) { const v = d.asks.match(EXACT.find(([re]) => re.test(d.file))?.[2] ?? /^$/)?.[1]; if (v) mine = [{ sys: system, name: d.name, version: v }]; }
    // A lockfile that was left behind: what the build would take is not what it says.
    const n = d.asks.match(/^[\^~=v]*\s*(\d[\d.]*)/)?.[1], fits = (p) => !n || n === '0' || line(p.version) === line(n);
    const old = mine.length && !mine.some(fits) ? mine[0].version : ''; if (old) mine = []; else mine = mine.filter(fits);
    if (!mine.length) (d.idle ? notes : stop).push(`${d.file}: ${d.name} ${d.asks}: ${d.idle ? 'no crate takes it, so it does not come in' : `${old ? `the lockfile still has ${old}` : 'no lockfile says which version comes in'}. Commit the lockfile with it${system === 'cargo' || system === 'npm' ? '' : ', or write the exact version'}.`}`);
    for (const p of mine) { const q = come.get(id(p)) ?? p; if (!q.from) { come.set(id(p), q); q.direct = true; q.declared = d.declared; } }
  }

  const all = [...come.values()];
  if (all.length) {
    await advisories(all);
    await each(all, async (p) => { p.info = await registry(p, `/versions/${encodeURIComponent(p.version)}`); });
    await each(all, async (p) => {
      const name = `${p.name} ${p.version}`, no = [], say = [];
      no.push(...worst(p.bad.filter((b) => stops(b, p.direct, level)))); say.push(...worst(p.bad.filter((b) => !stops(b, p.direct, level))));
      if (!p.info) no.push('it is not in the registry\'s public data (too new, or it does not exist)');
      else {
        const age = days(p.info.publishedAt);
        if (p.info.isDeprecated) (p.direct || /yank/i.test(p.info.deprecatedReason) ? no : say).push(`withdrawn or deprecated: ${(p.info.deprecatedReason || 'by its author').slice(0, 110)}`);
        const min = p.direct ? minDays : Math.min(3, minDays);
        if (!(age >= min)) {
          p.better = await suggest(p, min, level);
          // The fix: there are older ones to compare it with, and something stops every one of them.
          const fix = !p.better && !no.length && p.older > 0;
          (fix ? say : no).push(`released ${Number.isNaN(age) ? 'at an unknown date' : `${age} days ago`}: at least ${min} (AES_DEPS_MIN_DAYS)${fix ? ', but every older one has something against it' : ''}`);
        }
        if (p.direct && !p.declared) {
          const first = days(Math.min(...((await registry(p))?.versions ?? []).map((v) => Date.parse(v.publishedAt)).filter(Boolean)));
          if (!(first >= 90)) no.push(`the package itself is ${Number.isFinite(first) ? `${first} days old` : 'of an unknown age'}: at least 90`);
        }
        const l = licence(p.info.licenses);
        if (l) (p.direct && !p.declared ? no : say).push(`licence: ${l}`);
      }
      if (no.length) {
        const better = p.better ?? await suggest(p, p.direct ? minDays : Math.min(3, minDays), level);
        stop.push(...no.map((r) => `${name}${p.direct ? '' : ' (indirect)'}: ${r}`), `${name}: ${!better ? 'no version without it: another package, or the project\'s own code'
          : !p.direct && line(better) !== line(p.version) ? `only ${better}, which is not compatible: update the package that brings it (${p.sys === 'cargo' ? `cargo tree -i ${p.name}` : 'see who asks for it'}), or another one`
          : `${better} has nothing against it${p.sys === 'cargo' ? `: cargo update ${p.name}@${p.version} --precise ${better}` : p.sys === 'npm' && p.direct ? `: npm install --package-lock-only ${p.name}@${better}` : ''}`}`);
      }
      notes.push(...say.map((r) => `${name}${p.direct ? '' : ' (indirect)'}: ${r}`));
      if (p.direct && !no.length) fine.push(name);
    }, 8);
  }
  if (stop.length || other.length) { console.log([...stop.sort(), ...other.map((l) => `the human decides: ${l}`), ...notes.sort().map((l) => `note: ${l}`)].join('\n')); process.exit(stop.length ? 1 : 4); }
  console.log([`${all.length} new version${all.length === 1 ? '' : 's'}, nothing against ${all.length === 1 ? 'it' : 'them'}${fine.length ? `; asked for: ${fine.sort().join(', ')}` : ''}`, ...notes.sort().map((l) => `note: ${l}`)].join('\n'));
}
main().catch((e) => { console.log(`could not be checked: ${e instanceof Unreachable ? `no answer from ${e.message}` : e.stack}`); process.exitCode = 3; });
