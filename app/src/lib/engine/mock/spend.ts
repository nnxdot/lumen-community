// Spend and budgets in the MockEngine (PROTOCOL-2.md, round 9 lane spend): the ledger, `spend.get`, `spend.thread`
// and `spend.budget` as lumen-engine answers them, on this browser's calendar. Loaded the first time a spend method is
// called. The demo's month is made up, the same on every load (seeded by the threads' ids): Claude Code's replies
// cost money, Codex's and Cursor's say tokens only, as the real agents do. A reply that ends in the mock is counted
// in made-up tokens (money only where its entry says it), and a budget it takes past 80% or its limit is said once.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { MockThread, World } from './world';
// r29-spending (Sam's 132): the use outside Lumen.
import { outsideOf, setOutside } from './spend-outside';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  now(): number;
  spendEnded?: (t: MockThread, e: P.AgentEntry | undefined) => void;
  spendStop?: (method: P.Method, p: Record<string, unknown>) => string | undefined;
}

interface Rec {
  id: string;
  thread: string;
  project?: string;
  agent: string;
  model?: string;
  at: number;
  i: number;
  o: number;
  cr: number;
  cw: number;
  usd?: number;
}
interface Book {
  recs: Rec[];
  all?: number;
  projects: Map<string, number>;
  /** r11-more: budgets in tokens; what a budget covers has one or the other. */
  allTokens?: number;
  projectTokens: Map<string, number>;
  said: Set<string>;
}

const books = new WeakMap<World, Book>();
const DAY = 86_400_000;
const WARN = 0.8;
const bad = (m: string) => new EngineError('bad-request', m);
/** Agents whose replies say what they cost (Claude Code's `total_cost_usd`, OpenCode's, ACP's in dollars). */
const PRICED = new Set(['claude', 'opencode']);

function seeded(s: string) {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return () => {
    h = Math.imul(h ^ (h >>> 15), 2246822507);
    h = Math.imul(h ^ (h >>> 13), 3266489909);
    return ((h ^= h >>> 16) >>> 0) / 4294967296;
  };
}

function month(now: number) {
  const d = new Date(now);
  const start = new Date(d.getFullYear(), d.getMonth(), 1).getTime();
  const end = new Date(d.getFullYear(), d.getMonth() + 1, 1).getTime();
  const today = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  return { start, end, today };
}

/** A made-up reply of an agent's kind: what it might use and, for an agent that says it, what it cost. */
function made(rand: () => number, agent: string, scale = 1): Omit<Rec, 'id' | 'thread' | 'project' | 'agent' | 'model' | 'at'> {
  const i = Math.round((200 + rand() * 4_000) * scale);
  const o = Math.round((300 + rand() * 3_000) * scale);
  const cr = Math.round((8_000 + rand() * 90_000) * scale);
  const cw = Math.round((rand() * 6_000) * scale);
  const usd = PRICED.has(agent) ? Math.round(((agent === 'claude' ? 0.18 : 0.03) + rand() * (agent === 'claude' ? 1.4 : 0.6)) * scale * 1e4) / 1e4 : undefined;
  return { i, o, cr, cw, ...(usd !== undefined ? { usd } : {}) };
}

/** The data set's month: each thread's replies so far, and a history of earlier days so the month has a shape. */
function seed(m: Inside): Book {
  const book: Book = { recs: [], projects: new Map(), projectTokens: new Map(), said: new Set() };
  const now = m.now();
  const mo = month(now);
  const threads = [...m.threads.values()].filter((t) => t.shell.agentId !== 'fake' || t.entries.length);
  // The worst data set: many threads, long names; its month is costly and past its budgets.
  const worst = threads.length >= 40 || m.w.projects.some((p) => p.name.length > 24);
  for (const t of threads) {
    const rand = seeded(t.shell.id);
    const agent = t.shell.agentId;
    const model = t.shell.model;
    const replies = t.entries.filter((e): e is P.AgentEntry => e.type === 'agent' && e.state !== 'working');
    // Earlier days of this month in the same thread: up to six, on days before today.
    const before = Math.floor(rand() * 7);
    const daysGone = Math.max(1, Math.floor((now - mo.start) / DAY));
    for (let k = 0; k < before; k++) {
      const at = mo.start + Math.floor(rand() * daysGone) * DAY + 9 * 3_600_000 + Math.floor(rand() * 9 * 3_600_000);
      if (at >= now) continue;
      book.recs.push({ id: `seed-${t.shell.id}-${k}`, thread: t.shell.id, project: t.shell.projectId, agent, model, at, ...made(rand, agent, worst ? 40 : 1) });
    }
    // r12-settings: the 90 days before this month too, for the last 30 and 90 days and the graphs (a few replies a
    // thread, drawn after this month's so the month's figures stay as they were).
    const old = seeded(`old-${t.shell.id}`);
    const earlier = Math.floor(old() * 9);
    for (let k = 0; k < earlier; k++) {
      const at = mo.start - Math.ceil(old() * 88) * DAY + 9 * 3_600_000 + Math.floor(old() * 9 * 3_600_000);
      if (at >= mo.start || at <= now - 90 * DAY) continue;
      book.recs.push({ id: `old-${t.shell.id}-${k}`, thread: t.shell.id, project: t.shell.projectId, agent, model, at, ...made(old, agent, worst ? 40 : 1) });
    }
    for (const e of replies) {
      const at = Math.min(now - 60_000, Math.max(mo.start, e.at + (e.workedMs ?? 30_000)));
      const s = e.spent;
      const r = s
        ? { i: s.input ?? 0, o: s.output ?? 0, cr: s.cacheRead ?? 0, cw: s.cacheWrite ?? 0, ...(s.costUsd !== undefined ? { usd: s.costUsd } : {}) }
        : made(rand, e.agentId, worst ? 40 : 1);
      book.recs.push({ id: e.id, thread: t.shell.id, project: t.shell.projectId, agent: e.agentId, ...(e.model ?? model ? { model: e.model ?? model } : {}), at, ...r });
    }
  }
  // r12-settings (`?spend=many`, for the worst case's pictures): many projects with long names and every agent, over
  // the last 90 days, so the graphs and lists have more rows than they show.
  if (typeof location !== 'undefined' && new URLSearchParams(location.search).get('spend') === 'many') {
    const names = ['payments-gateway-eu-west-2-staging', 'ドキュメント翻訳パイプライン', 'mobile-app-android-foldables', 'infra/terraform-modules-shared', 'design-system-tokens-and-icons', 'data-warehouse-nightly-loads', 'customer-portal-legacy-php', 'research-notebooks', 'x', 'ops-runbooks-and-incident-reviews'];
    const rand = seeded('many');
    const agents = m.w.agents.filter((a) => a.installed || a.id === 'antigravity').map((a) => a.id);
    names.forEach((name, i) => {
      const id = `p-many-${i}`;
      if (!m.w.projects.some((p) => p.id === id)) {
        const p: P.Project = { ...m.w.projects[0], id, name, path: `/Users/you/Developer/${name}`, working: 0 };
        m.w.projects.push(p);
        m.emit('project', { project: p });
      }
      for (let k = 0; k < 40 - i * 3; k++) {
        const at = now - Math.floor(rand() * 89 * DAY) - 60_000;
        const agent = agents[Math.floor(rand() * agents.length)];
        book.recs.push({ id: `many-${i}-${k}`, thread: `t-many-${i}`, project: id, agent, at, ...made(rand, agent, 6) });
      }
    });
    // r24-usage: other accounts of one agent (`claude~2`, `claude~api`), which Spending folds into one Claude Code,
    // and replies through the last 24 hours for its 24 hours by the hour.
    const pool = [...agents, 'claude~2', 'claude~api'];
    for (let k = 0; k < 60; k++) {
      const agent = pool[Math.floor(rand() * pool.length)];
      const at = now - Math.floor(rand() * (k < 36 ? DAY - 120_000 : 30 * DAY)) - 60_000;
      book.recs.push({ id: `many-x-${k}`, thread: 't-many-0', project: 'p-many-0', agent, at, ...made(rand, agent.split('~')[0], 4) });
    }
  }
  // Round 13 (`?spend=one`, Sam's Fold report: the first day, tokens only; `?spend=none`: nothing counted yet).
  const want = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('spend') : null;
  if (want === 'none') book.recs = [];
  if (want === 'one') {
    const t0 = threads[0]?.shell;
    const rand = seeded('one');
    book.recs = [];
    const day = mo.today + 9 * 3_600_000;
    for (const [agent, n, scale] of [['codex', 7, 1.4], ['claude', 2, 0.25]] as const)
      for (let k = 0; k < n; k++) {
        const r = made(rand, agent, scale);
        delete r.usd;
        book.recs.push({ id: `one-${agent}-${k}`, thread: t0?.id ?? 't-one', agent, at: Math.min(now - 60_000, day + k * 600_000), ...r });
      }
  }
  book.recs.sort((a, b) => a.at - b.at);
  // The demo's budgets: all agents, and one project's past 80%, so both states show.
  const projectSpend = (id: string) => book.recs.filter((r) => r.project === id && r.at >= mo.start).reduce((n, r) => n + (r.usd ?? 0), 0);
  const total = book.recs.filter((r) => r.at >= mo.start).reduce((n, r) => n + (r.usd ?? 0), 0);
  if (total > 0) {
    // Never spent at the start: a data set's sends must go (the over state is set by a check or a person).
    book.all = worst ? Math.ceil(total / 0.88) : Math.max(5, Math.ceil(total * 2.2 / 5) * 5);
    const p = m.w.projects.map((x) => ({ id: x.id, spent: projectSpend(x.id) })).sort((a, b) => b.spent - a.spent)[0];
    if (p && p.spent > 0) book.projects.set(p.id, Math.max(1, Math.round(p.spent / 0.86)));
  }
  return book;
}

function book(m: Inside): Book {
  let b = books.get(m.w);
  if (!b) {
    b = seed(m);
    books.set(m.w, b);
    m.spendEnded = (t, e) => ended(m, t, e);
    m.spendStop = (method, p) => {
      if (method === 'thread.create' && typeof p.text === 'string' && p.text.trim()) return stop(m, p.projectId as string | undefined);
      if (method !== 'thread.send' && method !== 'thread.retry') return undefined;
      const t = m.threads.get(String(p.id));
      return t && t.shell.run !== 'working' && t.shell.run !== 'waiting' && p.at === undefined ? stop(m, t.shell.projectId) : undefined;
    };
  }
  return b;
}

const zero = (): P.SpendSum => ({ usd: 0, replies: 0, priced: 0, input: 0, output: 0, cacheRead: 0, cacheWrite: 0 });
function add(s: P.SpendSum, r: Rec) {
  s.replies += 1;
  s.input += r.i;
  s.output += r.o;
  s.cacheRead += r.cr;
  s.cacheWrite += r.cw;
  if (r.usd !== undefined) {
    s.usd += r.usd;
    s.priced += 1;
  }
}
const tidy = (s: P.SpendSum) => ({ ...s, usd: Math.round(s.usd * 1e6) / 1e6 });
const tok = (s: P.SpendSum) => s.input + s.output + s.cacheRead + s.cacheWrite;
function rows(m: Map<string, P.SpendSum>): P.SpendRow[] {
  return [...m]
    .map(([key, s]) => ({ key, ...tidy(s) }))
    .sort((a, b) => b.usd - a.usd || tok(b) - tok(a) || a.key.localeCompare(b.key));
}
function into(m: Map<string, P.SpendSum>, key: string, r: Rec) {
  let s = m.get(key);
  if (!s) m.set(key, (s = zero()));
  add(s, r);
}

function spentOn(b: Book, start: number, end: number, project?: string) {
  return b.recs.filter((r) => r.at >= start && r.at < end && (project === undefined || r.project === project)).reduce((n, r) => n + (r.usd ?? 0), 0);
}
function tokensOn(b: Book, start: number, end: number, project?: string) {
  return b.recs.filter((r) => r.at >= start && r.at < end && (project === undefined || r.project === project)).reduce((n, r) => n + r.i + r.o + r.cr + r.cw, 0);
}
function budgets(m: Inside, b: Book, now: number): P.Budget[] {
  const mo = month(now);
  const level = (spent: number, usd: number): P.BudgetLevel => (spent >= usd ? 'over' : spent >= usd * WARN ? 'warn' : 'ok');
  const r2 = (x: number) => Math.round(x * 1e6) / 1e6;
  const one = (id?: string): P.Budget | undefined => {
    const usd = id ? b.projects.get(id) : b.all;
    const tokens = id ? b.projectTokens.get(id) : b.allTokens;
    const spent = r2(spentOn(b, mo.start, mo.end, id));
    const pid = id ? { projectId: id } : {};
    if (tokens !== undefined) {
      const used = tokensOn(b, mo.start, mo.end, id);
      return { ...pid, usd: 0, spent, level: level(used, tokens), unit: 'tokens', tokens, spentTokens: used };
    }
    return usd === undefined ? undefined : { ...pid, usd, spent, level: level(spent, usd) };
  };
  const out: P.Budget[] = [];
  const all = one();
  if (all) out.push(all);
  const name = (id: string) => m.w.projects.find((p) => p.id === id)?.name.toLowerCase() ?? '';
  const ids = [...new Set([...b.projects.keys(), ...b.projectTokens.keys()])].filter((id) => m.w.projects.some((p) => p.id === id));
  for (const id of ids.sort((x, y) => name(x).localeCompare(name(y)) || x.localeCompare(y))) {
    const x = one(id);
    if (x) out.push(x);
  }
  return out;
}

export function report(m: Inside): P.SpendReport {
  const b = book(m);
  const now = m.now();
  const mo = month(now);
  const monthS = zero();
  const today = zero();
  const first = new Date(mo.start);
  const nDays = new Date(now).getDate();
  const days: P.SpendDay[] = Array.from({ length: nDays }, (_, i) => ({ day: new Date(first.getFullYear(), first.getMonth(), i + 1).getTime(), ...zero() }));
  const projects = new Map<string, P.SpendSum>();
  const agents = new Map<string, P.SpendSum>();
  const models = new Map<string, P.SpendSum>();
  const threads = new Map<string, P.SpendSum>();
  for (const r of b.recs) {
    if (r.at < mo.start || r.at >= mo.end) continue;
    add(monthS, r);
    if (r.at >= mo.today) add(today, r);
    const d = new Date(r.at).getDate() - 1;
    if (days[d]) add(days[d], r);
    into(projects, r.project ?? '', r);
    into(agents, r.agent, r);
    into(models, r.model ?? '', r);
    into(threads, r.thread, r);
  }
  const gone = (now - mo.start) / DAY;
  const length = Math.round((mo.end - mo.start) / DAY);
  const forecast = gone >= 1 && monthS.usd > 0 ? { usd: Math.round((monthS.usd / gone) * length * 1e6) / 1e6, perDay: Math.round((monthS.usd / gone) * 1e6) / 1e6 } : undefined;
  return {
    start: mo.start,
    end: mo.end,
    now,
    month: tidy(monthS),
    today: tidy(today),
    days: days.map((d) => ({ ...d, usd: Math.round(d.usd * 1e6) / 1e6 })),
    projects: rows(projects),
    agents: rows(agents),
    models: rows(models),
    threads: rows(threads).slice(0, 10),
    ...(forecast ? { forecast } : {}),
    budgets: budgets(m, b, now),
    ...recentOf(b, now),
    ...((o) => (o ? { outside: o } : {}))(outsideOf(m.w, now)),
  };
}

/** r12-settings: the last 24 hours, 30 and 90 days back from now, and the last 30 days by project and by agent (the
 *  biggest six of each, the rest as `*`), as lumen-engine's `spend_recent`. */
const TREND_DAYS = 30;
const TREND_ROWS = 6;
function recentOf(b: Book, now: number): Pick<P.SpendReport, 'recent' | 'trend' | 'daily' | 'hourly'> {
  const recent = { day: zero(), days30: zero(), days90: zero() };
  const d0 = new Date(now);
  const start = new Date(d0.getFullYear(), d0.getMonth(), d0.getDate() - (TREND_DAYS - 1)).getTime();
  const dayOf = (t: number) => {
    const d = new Date(t);
    return Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() - start) / DAY);
  };
  type S = { usd: number[]; tokens: number[]; sum: P.SpendSum };
  const projects = new Map<string, S>();
  const agents = new Map<string, S>();
  for (const r of b.recs) {
    if (r.at <= now - 90 * DAY || r.at > now) continue;
    add(recent.days90, r);
    if (r.at > now - 30 * DAY) add(recent.days30, r);
    if (r.at > now - DAY) add(recent.day, r);
    if (r.at < start) continue;
    const d = dayOf(r.at);
    if (d < 0 || d >= TREND_DAYS) continue;
    for (const [map, key] of [[projects, r.project ?? ''], [agents, r.agent]] as const) {
      let e = map.get(key);
      if (!e) map.set(key, (e = { usd: Array(TREND_DAYS).fill(0), tokens: Array(TREND_DAYS).fill(0), sum: zero() }));
      e.usd[d] += r.usd ?? 0;
      e.tokens[d] += r.i + r.o + r.cr + r.cw;
      add(e.sum, r);
    }
  }
  const c = (x: number) => Math.round(x * 100) / 100;
  const series = (map: Map<string, S>): P.SpendSeries[] => {
    const v = [...map].sort((a, b) => b[1].sum.usd - a[1].sum.usd || tok(b[1].sum) - tok(a[1].sum) || a[0].localeCompare(b[0]));
    const out: P.SpendSeries[] = v.slice(0, TREND_ROWS).map(([key, e]) => ({ key, usd: e.usd.map(c), tokens: e.tokens }));
    const rest = v.slice(TREND_ROWS);
    if (rest.length) out.push({ key: '*', usd: Array.from({ length: TREND_DAYS }, (_, i) => c(rest.reduce((n, [, e]) => n + e.usd[i], 0))), tokens: Array.from({ length: TREND_DAYS }, (_, i) => rest.reduce((n, [, e]) => n + e.tokens[i], 0)) });
    return out;
  };
  return { recent: { day: tidy(recent.day), days30: tidy(recent.days30), days90: tidy(recent.days90) }, trend: { start, days: TREND_DAYS, projects: series(projects), agents: series(agents) }, daily: dailyOf(b, now), hourly: hourlyOf(b, now) };
}

/** r24-usage: the last 24 hours by the hour and by agent kind (every instance together), every kind, costliest first,
 *  as lumen-engine's `hourly` sends them: from the hour `now - 24 h` falls in, only what came after `now - 24 h`. */
const HOUR = 3_600_000;
function hourlyOf(b: Book, now: number): P.SpendHourly {
  const from = now - DAY;
  const start = Math.floor(from / HOUR) * HOUR;
  const n = Math.min(25, Math.max(1, Math.ceil((now - start) / HOUR)));
  const replies = Array(n).fill(0);
  const kinds = new Map<string, { usd: number[]; tokens: number[]; sum: P.SpendSum }>();
  for (const r of b.recs) {
    if (r.at <= from || r.at > now) continue;
    const h = Math.min(n - 1, Math.floor((r.at - start) / HOUR));
    replies[h]++;
    const key = r.agent.split('~')[0];
    let e = kinds.get(key);
    if (!e) kinds.set(key, (e = { usd: Array(n).fill(0), tokens: Array(n).fill(0), sum: zero() }));
    e.usd[h] += r.usd ?? 0;
    e.tokens[h] += r.i + r.o + r.cr + r.cw;
    add(e.sum, r);
  }
  const c = (x: number) => Math.round(x * 1e6) / 1e6;
  const v = [...kinds].sort((a, x) => x[1].sum.usd - a[1].sum.usd || tok(x[1].sum) - tok(a[1].sum) || a[0].localeCompare(x[0]));
  return {
    start,
    hours: n,
    agents: v.map(([key, e]) => ({ key, usd: e.usd.map(c), tokens: e.tokens })),
    totals: v.map(([key, e]) => ({ key, ...tidy(e.sum) })),
    replies,
  };
}

/** r13-bots: the last 90 calendar days by agent (the biggest six, the rest as `*`) and each day's replies, as
 *  lumen-engine's `spend_recent` sends them for This month's chart. */
const DAILY_DAYS = 90;
function dailyOf(b: Book, now: number): P.SpendDaily {
  const d0 = new Date(now);
  const start = new Date(d0.getFullYear(), d0.getMonth(), d0.getDate() - (DAILY_DAYS - 1)).getTime();
  const dayOf = (t: number) => {
    const d = new Date(t);
    return Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() - start) / DAY);
  };
  const agents = new Map<string, { usd: number[]; tokens: number[]; sum: P.SpendSum }>();
  const replies = Array(DAILY_DAYS).fill(0);
  for (const r of b.recs) {
    if (r.at < start || r.at > now) continue;
    const d = dayOf(r.at);
    if (d < 0 || d >= DAILY_DAYS) continue;
    replies[d]++;
    // r24-usage: by agent kind, every kind (as lumen-engine sends them).
    const kind = r.agent.split('~')[0];
    let e = agents.get(kind);
    if (!e) agents.set(kind, (e = { usd: Array(DAILY_DAYS).fill(0), tokens: Array(DAILY_DAYS).fill(0), sum: zero() }));
    e.usd[d] += r.usd ?? 0;
    e.tokens[d] += r.i + r.o + r.cr + r.cw;
    add(e.sum, r);
  }
  const c = (x: number) => Math.round(x * 100) / 100;
  const v = [...agents].sort((a, x) => x[1].sum.usd - a[1].sum.usd || tok(x[1].sum) - tok(a[1].sum) || a[0].localeCompare(x[0]));
  const out: P.SpendSeries[] = v.map(([key, e]) => ({ key, usd: e.usd.map(c), tokens: e.tokens }));
  return { start, days: DAILY_DAYS, agents: out, replies };
}

function median(v: number[]) {
  const s = [...v].sort((a, b) => a - b);
  const h = s.length >> 1;
  return s.length % 2 ? s[h] : (s[h - 1] + s[h]) / 2;
}

export function thread(m: Inside, id: string): P.ThreadSpend {
  const t = m.threads.get(id);
  if (!t) throw new EngineError('not-found', 'no such thread');
  const b = book(m);
  const now = m.now();
  const mo = month(now);
  const all = zero();
  const today = zero();
  const monthS = zero();
  const models = new Map<string, P.SpendSum>();
  const own = b.recs.filter((r) => r.thread === id);
  for (const r of own) {
    add(all, r);
    if (r.at >= mo.today) add(today, r);
    if (r.at >= mo.start && r.at < mo.end) add(monthS, r);
    into(models, r.model ?? '', r);
  }
  const last = own.at(-1);
  let estimate: P.SpendEstimate | undefined;
  if (last) {
    const priced = (r: Rec) => (r.usd ?? 0) > 0 && r.model === last.model;
    const mine = own.filter(priced).slice(-5).map((r) => r.usd!);
    if (mine.length >= 2) estimate = { usd: Math.round(median(mine) * 1e6) / 1e6, samples: mine.length, from: 'thread' };
    else {
      const like = b.recs.filter((r) => r.thread !== id && r.project === t.shell.projectId && r.at >= now - 30 * DAY && priced(r)).slice(-10).map((r) => r.usd!);
      if (like.length >= 2) estimate = { usd: Math.round(median(like) * 1e6) / 1e6, samples: like.length, from: 'project' };
    }
  }
  return {
    threadId: id,
    all: tidy(all),
    today: tidy(today),
    month: tidy(monthS),
    models: rows(models),
    ...(own.length ? { first: own[0].at } : {}),
    ...(estimate ? { estimate } : {}),
    ...(own.length ? { session: `${t.shell.agentId}-session-${id.slice(-6)}` } : {}),
    ...(stop(m, t.shell.projectId) ? { stop: stop(m, t.shell.projectId) } : {}),
  };
}

function setBudget(m: Inside, p: { projectId?: string; usd: number; unit?: P.BudgetUnit; tokens?: number }): { budgets: P.Budget[] } {
  const inTokens = p.unit === 'tokens';
  if (inTokens && (typeof p.tokens !== 'number' || !Number.isInteger(p.tokens) || p.tokens < 0 || p.tokens > 1e12)) throw bad('a budget in tokens is a whole number of tokens, from 0 to 1,000,000,000,000');
  if (!inTokens && (typeof p.usd !== 'number' || !Number.isFinite(p.usd) || p.usd < 0 || p.usd > 1_000_000)) throw bad('a budget is a number of dollars, from 0 to 1,000,000');
  if (p.projectId && !m.w.projects.some((x) => x.id === p.projectId)) throw new EngineError('not-found', 'no such project');
  const b = book(m);
  const usd = inTokens ? (p.tokens ?? 0) : Math.round(p.usd * 100) / 100;
  // One budget for what it covers: set in one unit, the other's goes; 0 takes it away.
  if (p.projectId) {
    b.projects.delete(p.projectId);
    b.projectTokens.delete(p.projectId);
    if (usd > 0) (inTokens ? b.projectTokens : b.projects).set(p.projectId, usd);
  } else {
    b.all = !inTokens && usd > 0 ? usd : undefined;
    b.allTokens = inTokens && usd > 0 ? usd : undefined;
  }
  const mo = month(m.now());
  const spent = inTokens ? tokensOn(b, mo.start, mo.end, p.projectId) : spentOn(b, mo.start, mo.end, p.projectId);
  for (const [lvl, share] of [['over', 1], ['warn', WARN]] as const) if (usd <= 0 || spent < usd * share) b.said.delete(`${mo.start}|${p.projectId ?? ''}|${lvl}`);
  m.emit('spend', {});
  return { budgets: budgets(m, b, m.now()) };
}

/** A reply that ended in the mock: counted with a made-up figure of its agent's kind. */
function ended(m: Inside, t: MockThread, e: P.AgentEntry | undefined) {
  if (!e || e.state === 'working') return;
  const b = book(m);
  if (b.recs.some((r) => r.id === e.id)) return;
  const s = e.spent;
  const rand = seeded(e.id);
  // A reply that said nothing is counted in made-up tokens and no money, so no check's run can spend a data set's
  // budget by itself.
  const { usd: _none, ...tokens } = made(rand, e.agentId);
  void _none;
  const r: { i: number; o: number; cr: number; cw: number; usd?: number } = s ? { i: s.input ?? 0, o: s.output ?? 0, cr: s.cacheRead ?? 0, cw: s.cacheWrite ?? 0, ...(s.costUsd !== undefined ? { usd: s.costUsd } : {}) } : tokens;
  b.recs.push({ id: e.id, thread: t.shell.id, project: t.shell.projectId, agent: e.agentId, ...(e.model ? { model: e.model } : {}), at: m.now(), ...r });
  const crossed: P.SpendCrossed[] = [];
  if ((r.usd ?? 0) > 0 || r.i + r.o + r.cr + r.cw > 0) {
    const mo = month(m.now());
    for (const x of budgets(m, b, m.now())) {
      if (x.level === 'ok' || (x.projectId && x.projectId !== t.shell.projectId)) continue;
      const key = (l: string) => `${mo.start}|${x.projectId ?? ''}|${l}`;
      if (b.said.has(key(x.level))) continue;
      b.said.add(key(x.level));
      if (x.level === 'over') b.said.add(key('warn'));
      crossed.push({ ...(x.projectId ? { projectId: x.projectId } : {}), level: x.level, spent: x.spent, usd: x.usd, ...(x.unit ? { unit: x.unit, tokens: x.tokens, spentTokens: x.spentTokens } : {}) });
    }
  }
  if (!crossed.length) m.emit('spend', { threadId: t.shell.id });
  for (const c of crossed) m.emit('spend', { threadId: t.shell.id, crossed: c });
}

/** Why a new turn may not start: a budget it falls under is spent. */
export function stop(m: Inside, projectId: string | undefined): string | undefined {
  const b = books.get(m.w);
  if (!b) return undefined;
  const mo = month(m.now());
  const usd = (x: number) => `$${x.toFixed(2)}`;
  const tk = (x: number) => `${x.toLocaleString('en-US')} ${x === 1 ? 'token' : 'tokens'}`;
  if (b.allTokens !== undefined) {
    const used = tokensOn(b, mo.start, mo.end);
    if (used >= b.allTokens) return `Not started: this month's agents have used ${tk(used)} of the monthly budget for all agents (${tk(b.allTokens)}). Raise it on the Spending page to carry on.`;
  }
  const pt = projectId ? b.projectTokens.get(projectId) : undefined;
  if (projectId && pt !== undefined) {
    const used = tokensOn(b, mo.start, mo.end, projectId);
    const name = m.w.projects.find((p) => p.id === projectId)?.name ?? 'this project';
    if (used >= pt) return `Not started: this month's agents have used ${tk(used)} of ${name}'s monthly budget (${tk(pt)}). Raise it on the Spending page or in the project's settings to carry on.`;
  }
  if (b.all !== undefined) {
    const spent = spentOn(b, mo.start, mo.end);
    if (spent >= b.all) return `Not started: this month's agents have spent ${usd(spent)} of the monthly budget for all agents (${usd(b.all)}). Raise it on the Spending page to carry on.`;
  }
  const pb = projectId ? b.projects.get(projectId) : undefined;
  if (projectId && pb !== undefined) {
    const spent = spentOn(b, mo.start, mo.end, projectId);
    const name = m.w.projects.find((p) => p.id === projectId)?.name ?? 'this project';
    if (spent >= pb) return `Not started: this month's agents have spent ${usd(spent)} of ${name}'s monthly budget (${usd(pb)}). Raise it on the Spending page or in the project's settings to carry on.`;
  }
  return undefined;
}

/** Called by the MockEngine for each spend method. */
export async function handle(eng: unknown, method: P.Method, p: Record<string, unknown>): Promise<unknown> {
  const m = eng as Inside;
  switch (method) {
    case 'spend.get':
      return report(m);
    case 'spend.thread':
      return thread(m, String(p.threadId));
    case 'spend.budget':
      return setBudget(m, p as { projectId?: string; usd: number; unit?: P.BudgetUnit; tokens?: number });
    case 'spend.outside': {
      const r = setOutside(m.w, !!p.on);
      m.emit('spend', {});
      return r;
    }
  }
  throw bad(method);
}
