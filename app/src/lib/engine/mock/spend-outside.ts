// r29-spending (Sam's 132): the use outside Lumen in the MockEngine, as lumen-engine reads it from the agents' own
// histories (crates/lumen-engine/src/outside/). Made up, the same on every load: Claude Code's messages worked out from
// list prices (and one model the list does not know, in tokens only), Codex's worked out, Pi's with the money its files
// write. `?outside=none`: histories found and nothing in them; `?outside=many`: many models with long names over 90
// days (the worst case); `?outside=gone`: an engine before it (no `outside`). Settings' switch is kept per world.
import type * as P from '../../protocol/types';

const DAY = 86_400_000;
const HOUR = 3_600_000;

interface Use {
  agent: string;
  model: string;
  at: number;
  i: number;
  o: number;
  cr: number;
  cw: number;
  usd?: number;
}

/** Dollars per million tokens (in, out, cache read, cache write), as outside/price.rs has them. */
const PRICES: Record<string, [number, number, number, number]> = {
  'claude-sonnet-4-5-20250929': [3, 15, 0.3, 3.75],
  'claude-haiku-4-5': [1, 5, 0.1, 1.25],
  'gpt-5-codex': [1.25, 10, 0.125, 0],
  'gpt-5.1-codex-mini': [0.25, 2, 0.025, 0],
};

const offs = new WeakSet<object>();

export function setOutside(world: object, on: boolean) {
  if (on) offs.delete(world);
  else offs.add(world);
  return { on };
}

function seeded(s: string) {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return () => {
    h = Math.imul(h ^ (h >>> 15), 2246822507);
    h = Math.imul(h ^ (h >>> 13), 3266489909);
    return ((h ^= h >>> 16) >>> 0) / 4294967296;
  };
}

function uses(now: number, want: string | null): Use[] {
  if (want === 'none') return [];
  const rand = seeded(`outside-${want ?? ''}`);
  const out: Use[] = [];
  const kinds: [string, string, number][] = [
    ['claude', 'claude-sonnet-4-5-20250929', 5],
    ['claude', 'claude-opus-5-5', 2],
    ['claude', 'claude-haiku-4-5', 1],
    ['codex', 'gpt-5-codex', 4],
    ['pi', 'claude-sonnet-4-5', 1],
  ];
  if (want === 'many') {
    for (const m of ['anthropic/claude-sonnet-4-5-with-a-very-long-provider-suffix-20250929', 'openrouter/qwen/qwen3-coder-480b-a35b-instruct-turbo', 'gpt-5.1-codex-mini', 'gemini-2.5-pro-preview-06-05', 'deepseek-v3.2-exp', 'kimi-k2-0905-preview', 'glm-4.6']) {
      kinds.push([m.includes('gpt') ? 'codex' : m.includes('gemini') ? 'pi' : 'opencode', m, 1]);
    }
  }
  const spanDays = want === 'many' ? 89 : 40;
  for (const [agent, model, weight] of kinds) {
    const n = Math.round(weight * (want === 'many' ? 30 : 12));
    for (let k = 0; k < n; k++) {
      // Most of it in the last days, some through the whole span, a few in the last 24 hours.
      const back = k < 3 ? rand() * (DAY - 2 * HOUR) : rand() < 0.6 ? rand() * 12 * DAY : rand() * spanDays * DAY;
      const at = now - Math.floor(back) - 60_000;
      const i = Math.round(200 + rand() * 6_000);
      const o = Math.round(300 + rand() * 4_000);
      const cr = agent === 'codex' ? Math.round(rand() * 40_000) : Math.round(20_000 + rand() * 180_000);
      const cw = agent === 'claude' ? Math.round(rand() * 9_000) : 0;
      const usd = agent === 'pi' || agent === 'opencode' ? Math.round((0.01 + rand() * 0.2) * 1e4) / 1e4 : undefined;
      out.push({ agent, model, at, i, o, cr, cw, ...(usd !== undefined ? { usd } : {}) });
    }
  }
  return out;
}

const zero = (): P.OutsideSum => ({ usd: 0, replies: 0, priced: 0, input: 0, output: 0, cacheRead: 0, cacheWrite: 0, worked: 0, unpriced: 0 });
const round = (x: number) => Math.round(x * 1e6) / 1e6;
const tokens = (s: { input: number; output: number; cacheRead: number; cacheWrite: number }) => s.input + s.output + s.cacheRead + s.cacheWrite;

function add(s: P.OutsideSum, u: Use) {
  s.replies++;
  s.input += u.i;
  s.output += u.o;
  s.cacheRead += u.cr;
  s.cacheWrite += u.cw;
  if (u.usd !== undefined) {
    s.usd += u.usd;
    s.priced++;
    return;
  }
  const p = PRICES[u.model];
  if (p) s.worked += (u.i * p[0] + u.o * p[1] + u.cr * p[2] + u.cw * p[3]) / 1e6;
  else s.unpriced++;
}

function rows(m: Map<string, P.OutsideSum>): P.OutsideRow[] {
  return [...m.entries()]
    .map(([key, s]) => ({ key, ...s, usd: round(s.usd), worked: round(s.worked) }))
    .sort((a, b) => b.usd + b.worked - (a.usd + a.worked) || tokens(b) - tokens(a) || a.key.localeCompare(b.key));
}

function range(list: Use[]): P.OutsideRange {
  const sum = zero();
  const agents = new Map<string, P.OutsideSum>();
  const models = new Map<string, P.OutsideSum>();
  for (const u of list) {
    add(sum, u);
    add(agents.get(u.agent) ?? agents.set(u.agent, zero()).get(u.agent)!, u);
    // As the engine's `model_key`: no provider's prefix, no date at the end.
    const mk = (u.model.split('/').at(-1) ?? u.model).replace(/-\d{8}$/, '');
    add(models.get(mk) ?? models.set(mk, zero()).get(mk)!, u);
  }
  return { sum: { ...sum, usd: round(sum.usd), worked: round(sum.worked) }, agents: rows(agents), models: rows(models) };
}

function series(list: Use[], n: number, slot: (u: Use) => number): { agents: P.SpendSeries[]; totals: P.SpendRow[]; replies: number[] } {
  const by = new Map<string, { usd: number[]; tokens: number[]; sum: P.OutsideSum }>();
  const replies = Array(n).fill(0);
  for (const u of list) {
    const d = slot(u);
    if (d < 0 || d >= n) continue;
    replies[d]++;
    const e = by.get(u.agent) ?? by.set(u.agent, { usd: Array(n).fill(0), tokens: Array(n).fill(0), sum: zero() }).get(u.agent)!;
    const one = zero();
    add(one, u);
    e.usd[d] += one.usd + one.worked;
    e.tokens[d] += tokens(one);
    add(e.sum, u);
  }
  const all = [...by.entries()].sort((a, b) => b[1].sum.usd + b[1].sum.worked - (a[1].sum.usd + a[1].sum.worked));
  return {
    agents: all.map(([key, e]) => ({ key, usd: e.usd.map(round), tokens: e.tokens })),
    totals: all.map(([key, e]) => {
      const { worked: _w, unpriced: _u, ...s } = e.sum;
      return { key, ...s, usd: round(e.sum.usd + e.sum.worked) };
    }),
    replies,
  };
}

/** `SpendReport.outside` for the mock's report, or undefined (`?outside=gone`, an engine before it). */
export function outsideOf(world: object, now: number): P.SpendOutside | undefined {
  const want = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('outside') : null;
  if (want === 'gone') return undefined;
  const empty = range([]);
  const d0 = new Date(now);
  const first90 = new Date(d0.getFullYear(), d0.getMonth(), d0.getDate() - 89).getTime();
  const start24 = Math.floor((now - DAY) / HOUR) * HOUR;
  const n24 = Math.min(25, Math.max(1, Math.ceil((now - start24) / HOUR)));
  if (offs.has(world)) {
    return { on: false, sources: [], month: empty, day: empty, days30: empty, days90: empty, daily: { start: first90, days: 90, agents: [], replies: Array(90).fill(0) }, hourly: { start: start24, hours: n24, agents: [], totals: [], replies: Array(n24).fill(0) } };
  }
  const all = uses(now, want).filter((u) => u.at <= now);
  const mStart = new Date(d0.getFullYear(), d0.getMonth(), 1).getTime();
  const dayIndex = (t: number) => {
    const d = new Date(t);
    return Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() - first90) / DAY);
  };
  const daily = series(all, 90, (u) => dayIndex(u.at));
  const hourly = series(all.filter((u) => u.at > now - DAY), n24, (u) => Math.min(n24 - 1, Math.floor((u.at - start24) / HOUR)));
  const sources: P.OutsideSource[] = [
    { agent: 'claude', files: want === 'many' ? 2_418 : 214, money: false },
    { agent: 'codex', files: want === 'many' ? 903 : 57, money: false },
    { agent: 'pi', files: 9, money: true },
    ...(want === 'many' ? [{ agent: 'opencode', files: 1, money: true }] : []),
  ];
  return {
    on: true,
    readAt: now - 2 * 60_000,
    sources,
    month: range(all.filter((u) => u.at >= mStart)),
    day: range(all.filter((u) => u.at > now - DAY)),
    days30: range(all.filter((u) => u.at > now - 30 * DAY)),
    days90: range(all.filter((u) => u.at > now - 90 * DAY)),
    daily: { start: first90, days: 90, agents: daily.agents, replies: daily.replies },
    hourly: { start: start24, hours: n24, agents: hourly.agents, totals: hourly.totals, replies: hourly.replies },
  };
}
