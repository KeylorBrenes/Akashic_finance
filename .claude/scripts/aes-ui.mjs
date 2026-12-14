#!/usr/bin/env node
// AES — The browser of the manual test (2.7.2): steps as words, run by aes-probe.sh ui. See its header.
// Usage: node aes-ui.mjs <worktree> <base url> [--width N] [--height N] <steps...>
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { mkdtempSync } from 'node:fs';

const [wt, base, ...argv] = process.argv.slice(2);
let width = 1280, height = 800;
const steps = [];
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === '--width') { width = Number(argv[++i]); continue; }
  if (argv[i] === '--height') { height = Number(argv[++i]); continue; }
  steps.push(argv[i]);
}
let pw;
try {
  const req = createRequire(join(wt, 'tests/acceptance/package.json'));
  try { pw = req('playwright'); } catch { pw = req('@playwright/test'); }
} catch {
  console.error('aes-ui: Playwright is not installed in tests/acceptance (npm --prefix tests/acceptance ci).');
  process.exit(3);
}
const arity = { goto: 1, fill: 2, click: 1, press: 1, select: 2, expect: 1, absent: 1, wait: 1, shot: 1 };
const out = mkdtempSync(join(tmpdir(), 'aes-ui-'));
const browser = await pw.chromium.launch();
const page = await browser.newPage({ viewport: { width, height } });
const problems = [];
page.on('console', (m) => { if (m.type() === 'error') problems.push(`console: ${m.text()}`); });
page.on('pageerror', (e) => problems.push(`page error: ${e.message}`));
page.on('response', (r) => { if (r.status() >= 500) problems.push(`HTTP ${r.status()} ${r.url()}`); });

// A control by its label, its role and name, or its text: what a person would look for.
// A button, else a link, else any text, in that order: `.or()` takes the first in the page's order, so a
// heading with the button's words won the click (aes-todo US-005, 2.9.2).
const target = async (name) => {
  for (const l of [page.getByRole('button', { name }), page.getByRole('link', { name }), page.getByText(name, { exact: false })]) {
    if (await l.count()) return l.first();
  }
  return page.getByRole('button', { name }).first();   // nothing yet: wait for the button (the timeout says so)
};
let failed = 0;
for (let i = 0; i < steps.length;) {
  const verb = steps[i]; const n = arity[verb];
  if (n === undefined) { console.error(`aes-ui: unknown step "${verb}" (goto, fill, click, press, select, expect, absent, wait, shot)`); failed = 1; break; }
  const a = steps.slice(i + 1, i + 1 + n); i += 1 + n;
  const label = `${verb} ${a.map((x) => JSON.stringify(x)).join(' ')}`;
  try {
    if (verb === 'goto') await page.goto(new URL(a[0], base).href);
    else if (verb === 'fill') await page.getByLabel(a[0]).first().fill(a[1]);
    else if (verb === 'click') await (await target(a[0])).click({ timeout: 5000 });
    else if (verb === 'press') await page.keyboard.press(a[0]);
    else if (verb === 'select') await page.getByLabel(a[0]).first().selectOption({ label: a[1] });
    else if (verb === 'expect') await page.getByText(a[0], { exact: false }).first().waitFor({ timeout: 5000 });
    else if (verb === 'absent') { if (await page.getByText(a[0], { exact: false }).count()) throw new Error('it is there'); }
    else if (verb === 'wait') await page.waitForTimeout(Number(a[0]));
    else if (verb === 'shot') { const f = join(out, `${a[0].replace(/[^\w-]/g, '_')}.png`); await page.screenshot({ path: f, fullPage: true }); console.log(`  screenshot: ${f}`); }
    console.log(`✓ ${label}`);
  } catch (e) {
    console.log(`✗ ${label}: ${String(e.message).split('\n')[0]}`);
    const f = join(out, `failed-step-${i}.png`); await page.screenshot({ path: f, fullPage: true }).catch(() => {});
    console.log(`  screenshot of the failure: ${f}`);
    failed = 1; break;
  }
}
console.log(`URL at the end: ${page.url()}`);
for (const p of problems) console.log(`! ${p}`);
await browser.close();
process.exit(failed);
