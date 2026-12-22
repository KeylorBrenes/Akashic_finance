// Read usage metadata only for sessions associated with the item. Never persist prompts.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import readline from 'node:readline';

const list = dir => { try { return fs.readdirSync(dir); } catch { return []; } };
async function* events(file) {
  try {
    for await (const line of readline.createInterface({input: fs.createReadStream(file)})) {
      try { yield JSON.parse(line); } catch { /* incomplete final event */ }
    }
  } catch { /* local history may have been removed */ }
}
const valid = id => /^[a-zA-Z0-9_-]+$/.test(id);
const usd = v => 'USD ' + v.toFixed(4);

export async function usage({main, common, id, env, opt, reviews, threads, read}) {
  const summary = [];
  const home = os.homedir();
  const claude = process.env.CLAUDE_CONFIG_DIR || path.join(home, '.claude');
  const project = path.join(claude, 'projects', main.replace(/[^a-zA-Z0-9]/g, '-'));
  const sessions = new Set(read(path.join(common, 'aes-usage', id)).split(/\s+/).filter(valid));
  if (valid(opt('claude-session'))) sessions.add(opt('claude-session'));
  const from = opt('start') ? Date.parse(opt('start')) : -Infinity;
  const until = opt('end') ? Date.parse(opt('end')) + 59999 : Infinity;
  const messages = new Map();
  for (const sid of sessions) {
    const children = path.join(project, sid, 'subagents');
    const files = [path.join(project, sid + '.jsonl'), ...list(children).filter(f => f.endsWith('.jsonl')).map(f => path.join(children, f))];
    for (const file of files) for await (const e of events(file)) {
      const time = Date.parse(e?.timestamp);
      if (time < from || time > until) continue;
      const m = e?.message;
      if (e?.type === 'assistant' && m?.usage && m.id) messages.set(m.id, m);
    }
  }
  let prices = {};
  try { prices = JSON.parse(read('.aes/model-prices.json') || '{}'); } catch { console.warn('Invalid AES model prices'); }
  // https://platform.claude.com/docs/en/about-claude/pricing
  // Standard USD/MTok: input, output, cache read, 5m write, 1h write.
  prices = {'claude-opus-5-6':[4,20,0.2,5,8], 'claude-sonnet-5-6':[2,10,0.1,2.5,4], ...prices};
  const byModel = new Map();
  for (const m of messages.values()) {
    const u = m.usage, hour = u.cache_creation?.ephemeral_1h_input_tokens || 0;
    const totals = byModel.get(m.model) || [0,0,0,0,0];
    const values = [u.input_tokens, u.output_tokens, u.cache_read_input_tokens,
      Math.max(0, (u.cache_creation_input_tokens || 0) - hour), hour];
    byModel.set(m.model, totals.map((n,i) => n + (Number(values[i]) || 0)));
  }
  let subtotal = 0, priced = 0;
  for (const [model, totals] of byModel) {
    const rates = prices?.[model];
    let estimate = 'USD ?';
    if (Array.isArray(rates) && rates.length === 5 && rates.every(Number.isFinite)) {
      const value = totals.reduce((v,n,i) => v+n*rates[i],0)/1e6;
      subtotal += value;
      priced++;
      estimate = usd(value);
    }
    summary.push(`Claude ${model} ${totals.join('/')} tok (API ~${estimate})`);
  }
  if (priced > 1) summary.push(`Claude API ~${usd(subtotal)} (${priced}/${byModel.size})`);
  const base = path.join(process.env.CODEX_HOME || path.join(home,'.codex'), 'sessions');
  const windows = new Map();
  let tokens = 0;
  for (const [sid, date] of threads) {
    const dir = path.join(base,date.slice(0,4), date.slice(4,6), date.slice(6,8));
    const filename = list(dir).find(f => valid(sid) && f.endsWith('-' + sid + '.jsonl'));
    if (!filename) continue;
    let last = 0;
    for await (const e of events(path.join(dir, filename))) {
      const p = e?.payload;
      if (p?.type !== 'token_count') continue;
      last = p.info?.total_token_usage?.total_tokens ?? last;
      for (const k of ['primary','secondary']) {
        const w = p.rate_limits?.[k];
        if (!Number.isFinite(w?.used_percent) || !w.window_minutes) continue;
        const key = w.window_minutes + '/' + w.resets_at;
        const range = windows.get(key) || {};
        if (!range.first || e.timestamp < range.first) Object.assign(range,{first:e.timestamp,from:w.used_percent});
        if (!range.last || e.timestamp >= range.last) Object.assign(range,{last:e.timestamp,to:w.used_percent});
        windows.set(key,range);
      }
    }
    tokens += last;
  }
  if (tokens) summary.push(`Codex ${tokens} tok`);
  for (const [key,r] of windows) summary.push(`Codex ${Number(key.split('/')[0])/60}h ${r.from}→${r.to}% (account)`);
  const setting = key => env.match(new RegExp('^'+key+'="?([^"\\n]+)', 'm'))?.[1] || '';
  const rates = setting('AES_OC_LIST_PRICE').trim().split(/\s+/).map(Number);
  const peak = setting('AES_OC_PEAK_UTC').split(' ').map(s => s.split('-').map(Number));
  let total=0, known=0;
  const calls = reviews.filter(r => ['full','incremental'].includes(r.mode));
  for (const r of calls) {
    if (r.model === 'deepseek/deepseek-flash' && rates.length === 3 && rates.every(Number.isFinite)
        && Number.isFinite(r.input) && Number.isFinite(r.output)) {
      const d = new Date(r.timestamp);
      const high = d.getUTCDay() > 0 && d.getUTCDay() < 6 && peak.some(([a,b]) => d.getUTCHours() >= a && d.getUTCHours() < b);
      total += (r.input*rates[0]+(r.output+(r.reasoning||0))*rates[1]+(r.cached||0)*rates[2])*(high?2:1)/1e6;
    } else if (Number.isFinite(r.cost)) total += r.cost;
    else continue;
    known++;
  }
  if (known) summary.push(`OCR ~${usd(total)} (${known}/${calls.length})`);
  return summary;
}
