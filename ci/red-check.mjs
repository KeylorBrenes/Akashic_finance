// AES — Check of confirmed RED (AES 05 §2.2) and of traceability (03 §6), layer L3.
//
// Reads the Playwright JSON report of ONE story's tests run against the current
// code and requires that:
//   1. tests RAN (a build or configuration error is not RED);
//   2. none passes (a test that passes against the base does not test the new functionality);
//   3. none is skipped (skip/fixme);
//   4. they do not all fail because something is not built, installed or running (2.26.0): with the binaries missing,
//      the nine tests of a defect failed and it was taken for its RED (Akashic_finance BUG-011).
// Exception: "bootstrap RED". If the base has no application code yet (initial
// enabler), it is accepted that no test runs because the servers do not start.
//
// Traceability (optional, if the item's specification is passed): each test must start its
// title with a criterion ID (AC-NN) or a defect ID (BUG-NNN) that exists in the specification's
// table, and carry its tag (@<ID>-AC-NN or @BUG-NNN). A test without an approved criterion
// is not accepted (FL-001 in the sandbox).
//
// Usage: node red-check.mjs <report.json> <item-ID> <bootstrap: 0|1> [<specification.md>]
// It prints a table test → status → first line of the error, so that the human can check
// that each test fails for the expected reason.
import { readFileSync, existsSync, readdirSync } from 'node:fs';

const [reportPath, story, bootstrapArg, specPath] = process.argv.slice(2);
const bootstrap = bootstrapArg === '1';
const fail = (msg) => { console.log(`::error::${msg}`); process.exit(1); };
const ok = (msg) => { console.log(msg); process.exit(0); };

let report = null;
if (reportPath && existsSync(reportPath)) {
  try { report = JSON.parse(readFileSync(reportPath, 'utf8')); } catch { report = null; }
}

const tests = [];
const walk = (suite, parents = []) => {
  const path = suite.title ? [...parents, suite.title] : parents;
  for (const spec of suite.specs ?? []) {
    for (const t of spec.tests ?? []) {
      const results = t.results ?? [];
      const last = results[results.length - 1];
      const message = (last?.error?.message ?? last?.errors?.[0]?.message ?? '')
        .replace(/\u001b\[[0-9;]*m/g, '').split('\n').find((l) => l.trim()) ?? '';
      const tags = [...(spec.tags ?? []), ...(t.tags ?? [])].map((x) => (x.startsWith('@') ? x : `@${x}`));
      const whole = [last?.error, ...(last?.errors ?? [])].map((e) => e?.message ?? '').join('\n').replace(/\u001b\[[0-9;]*m/g, '');
      tests.push({ whole, title: spec.title, tags, status: last?.status ?? 'notRun', outcome: t.status, message: message.trim(), duration: last?.duration ?? 0 });
    }
  }
  for (const child of suite.suites ?? []) walk(child, path);
};
for (const s of report?.suites ?? []) walk(s);

const globalErrors = (report?.errors ?? []).map((e) =>
  (e.message ?? '').replace(/\u001b\[[0-9;]*m/g, '').split('\n').find((l) => l.trim()) ?? '');
const executed = tests.filter((t) => t.status !== 'notRun' && t.status !== 'skipped');

console.log(`Item: @${story} | tests found: ${tests.length} | run: ${executed.length}`);
for (const t of tests) console.log(`  - [${t.status}] ${t.title}${t.message ? `  →  ${t.message.slice(0, 160)}` : ''}`);
for (const e of globalErrors) console.log(`  ! global error: ${e.slice(0, 200)}`);

// 2.1: the criterion → test matrix, generated from the titles. QA pastes this output into the plan
// instead of writing the matrix by hand (05 §2.2).
if (tests.length) {
  const crit = (t) => t.title.match(/^\s*((?:AC|BUG)-\d+)/)?.[1] ?? '—';
  const cell = (s) => s.replace(/\|/g, '\\|');
  console.log('\n| Criterion | Test | Result against the base | First line of the failure |\n|---|---|---|---|');
  for (const t of [...tests].sort((a, b) => crit(a).localeCompare(crit(b), 'en', { numeric: true })))
    console.log(`| ${crit(t)} | ${cell(t.title)} | ${t.status} | ${cell(t.message.slice(0, 120)) || '—'} |`);
  console.log('');
}

// Traceability: before RED, because a test without a criterion must not reach review.
if (specPath) {
  if (!existsSync(specPath)) fail(`The specification ${specPath} does not exist, so traceability cannot be checked.`);
  const spec = readFileSync(specPath, 'utf8');
  const ids = new Set([...spec.matchAll(/^\|\s*`?((?:AC|BUG)-\d+)`?\s*\|/gm)].map((m) => m[1]));
  if (ids.size === 0) fail(`The specification ${specPath} has no criteria table (rows "| AC-NN |" or "| BUG-NNN |").`);
  const problems = [];
  for (const t of tests) {
    const id = t.title.match(/^((?:AC|BUG)-\d+)\b/)?.[1];
    if (!id) { problems.push(`"${t.title}": the title does not start with a criterion ID`); continue; }
    if (!ids.has(id)) { problems.push(`"${t.title}": ${id} does not exist in the specification`); continue; }
    const tag = id.startsWith('BUG-') ? `@${id}` : `@${story}-${id}`;
    if (t.tags.length && !t.tags.includes(tag)) problems.push(`"${t.title}": the tag ${tag} is missing`);
  }
  if (problems.length) fail(`Traceability: ${problems.length} test(s) without an approved criterion or without a tag:\n  ${problems.join('\n  ')}`);
  console.log(`Traceability OK: ${tests.length} tests, all with a criterion from ${specPath}.`);
}

if (executed.length === 0) {
  if (bootstrap) {
    ok(`Bootstrap RED accepted: the base has no application code yet and no test got to run${globalErrors.length ? ` (${globalErrors[0].slice(0, 120)})` : ''}.`);
  }
  fail(`No test of @${story} got to run. A build, configuration or startup error does not show RED. Check the global errors.`);
}

const passed = tests.filter((t) => t.status === 'passed');
if (passed.length) {
  fail(`These tests PASS against the current code, so they do not test the new functionality: ${passed.map((t) => `"${t.title}"`).join(', ')}`);
}

const skipped = tests.filter((t) => t.status === 'skipped');
if (skipped.length) {
  fail(`There are skipped tests (skip/fixme) in @${story}: ${skipped.map((t) => `"${t.title}"`).join(', ')}`);
}

const notRun = tests.filter((t) => t.status === 'notRun');
if (notRun.length) {
  fail(`Some tests did not get to run: ${notRun.map((t) => `"${t.title}"`).join(', ')}`);
}

// The environment, not the feature. The signs are of a tool or a process that is missing, never of what a page or a
// response says: an assertion ("expect(…)") that quotes one of them is a real failure.
const ENVIRONMENT = [
  [/\bspawn(Sync)? \S+ (ENOENT|EACCES)\b/, 'a program that does not exist'],
  [/Executable doesn't exist at|playwright install/, "Playwright's browser is not installed"],
  [/Cannot find (module|package) /, 'a dependency that is not installed'],
  [/\b(command not found|is not recognized as an internal or external command)\b/, 'a command that does not exist'],
  [/Cannot connect to the Docker daemon|docker: not found/, 'Docker is not running'],
  [/^(?:Error: )?(?:Compil[aá] primero|Build (?:it )?first|Falta compilar|Not built)\b/im, 'the program is not built'],
];
// The project's own sign, in .claude/aes.env (what its test support says when something is not ready).
const own = process.env.AES_RED_ENVIRONMENT ?? (existsSync('.claude/aes.env') ? readFileSync('.claude/aes.env', 'utf8').match(/^AES_RED_ENVIRONMENT=(["']?)(.*?)\1\s*$/m)?.[2] : '');
if (own) try { ENVIRONMENT.push([new RegExp(own, 'im'), 'AES_RED_ENVIRONMENT']); } catch { console.log('::warning::AES_RED_ENVIRONMENT is not a valid expression.'); }
const environment = (t) => (/\bexpect(\.\w+)*\(/.test(t.whole.split('\n').find((l) => l.trim()) ?? '') ? null : ENVIRONMENT.find(([re]) => re.test(t.whole))?.[1] ?? null);
const missing = executed.map((t) => ({ t, why: environment(t) })).filter((x) => x.why);
if (missing.length && missing.length === executed.length) {
  // The first enabler: there is nothing to build yet, so a program that is missing is the expected reason.
  if (bootstrap) ok(`Bootstrap RED accepted: the base has no application code yet, and the ${executed.length} tests fail for that (${[...new Set(missing.map((x) => x.why))].join('; ')}).`);
  fail(`This is not RED: all ${executed.length} tests fail because of the environment (${[...new Set(missing.map((x) => x.why))].join('; ')}), before reaching what they check. Do this instead: build or install it and run them again. If what is missing is what this item creates, assert that it exists (expect), so that the test says so.`);
}
for (const { t, why } of missing) console.log(`::warning::"${t.title}" fails because of the environment (${why}): it does not show RED.`);
if (!missing.length && executed.length >= 3 && new Set(executed.map((t) => t.message)).size === 1) {
  console.log(`::warning::The ${executed.length} tests fail with the same line ("${executed[0].message.slice(0, 120)}"). Different criteria rarely do: check that it is not one common cause, such as the preparation of the test.`);
}

// A slow RED (2.6.2): each test waited for an element that does not exist yet. The workflow gives a short
// wait in AES_EXPECT_TIMEOUT; if playwright.config does not read it, say so with the line that fixes it.
const durations = executed.map((t) => t.duration).sort((a, b) => a - b);
const median = durations.length ? durations[Math.floor(durations.length / 2)] : 0;
const config = readdirSync('.').find((f) => /^playwright\.config\.(ts|js|mjs|cjs)$/.test(f));
const readsIt = config ? readFileSync(config, 'utf8').includes('AES_EXPECT_TIMEOUT') : true;
if (median > 8000 && !readsIt) {
  console.log(`::warning::The RED took ${Math.round(durations.reduce((a, b) => a + b, 0) / 1000)} s: each test waits ${Math.round(median / 1000)} s for an element that does not exist yet. QA: in ${config}, expect: { timeout: Number(process.env.AES_EXPECT_TIMEOUT ?? <the current value>) } (AES 05 §2.2).`);
}

ok(`RED confirmed: the ${executed.length} tests of @${story} ran and failed. Check above that each one fails for the expected reason.`);
