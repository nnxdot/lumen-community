// A bot outside the app in the MockEngine (docs/CHANNELS.md): channel.get, put and remove, hook.list, create, update
// and remove, bot.repos. Loaded the first time one is called. It behaves as lumen-engine does to the person: a token is
// kept (here in memory) and never sent back; a channel turned on waits for its code; Full access is never a channel's
// or a webhook's level; a webhook's address is given once. It reaches no service. The demo's Lumi answers Sam on
// Telegram and waits for her code on Discord, with one webhook; the worst data has every state at its longest.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { World } from './world';

interface Inside {
  w: World & { channels?: Book };
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  now(): number;
}
interface Book {
  lumi?: P.Reply<'channel.lumi'>;
  by: Map<string, P.BotChannel[]>;
  hooks: P.Hook[];
  repos: Map<string, string[]>;
  seeded: Set<string>;
}
const bad = (m: string) => new EngineError('bad-request', m);
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));
let n = 0;
const PORT = 52811;

function setOf(w: World): 'demo' | 'worst' | null {
  if (w.projects.some((p) => p.id === 'p-lumen' && p.name === 'lumen')) return 'demo';
  if (w.projects[0]?.name.startsWith('lumen-relay-staging')) return 'worst';
  return null;
}
const code = () => String(100000 + Math.floor(Math.random() * 900000));

function book(m: Inside): Book {
  m.w.channels ??= { by: new Map(), hooks: [], repos: new Map(), seeded: new Set() };
  return m.w.channels;
}

/** The data set's channels for a bot, made the first time its Settings ask. */
function seed(m: Inside, b: Book, botId: string, name: string) {
  if (b.seeded.has(botId)) return;
  b.seeded.add(botId);
  const set = setOf(m.w);
  const now = m.now();
  if (set === 'demo' && name === 'Lumi') {
    b.by.set(botId, [
      { kind: 'telegram', on: true, token: true, state: 'ready', handle: '@lumi_helper_bot', owner: { id: '42', name: '@sam', at: now - 86_400_000 }, access: 'plan', approvals: true },
      // r17-terms: `?claim=1`: someone sent the code and waits for her yes.
      typeof location !== 'undefined' && new URLSearchParams(location.search).get('claim') === '1'
        ? { kind: 'discord', on: true, token: true, state: 'binding', handle: 'Lumi#4821', claim: { id: 'U42', name: '@sam', at: now - 60_000 }, access: 'plan' }
        : { kind: 'discord', on: true, token: true, state: 'binding', handle: 'Lumi#4821', code: '482913', codeUntil: now + 9 * 60_000, access: 'plan' },
    ]);
    b.hooks.push({ id: 'hk-demo', name: 'Deploy failed', botId, text: 'Tell me what failed in the deploy and which commit did it.', access: 'plan', on: true, perHour: 20, createdAt: now - 3 * 86_400_000, lastAt: now - 2 * 3_600_000, count: 3 });
    const git = m.w.projects.filter((p) => p.isGit).slice(0, 1).map((p) => p.id);
    b.repos.set(botId, git);
  } else if (set === 'worst') {
    const long = 'a_very_long_bot_username_that_keeps_going_bot';
    b.by.set(botId, [
      { kind: 'telegram', on: true, token: true, state: 'failed', problem: "Telegram didn't take the token. Copy it again from @BotFather.", access: 'plan' },
      { kind: 'discord', on: true, token: true, state: 'ready', handle: long, owner: { id: '1029384756', name: 'Someone with a very long display name that wraps in places', at: now }, access: 'acceptEdits', approvals: true, profile: 'Discord answered 429: You are changing your avatar too fast. Try again later.' },
      { kind: 'slack', on: true, token: true, appToken: true, state: 'connecting', problem: 'Slack can’t be reached (no answer in 20 s).', handle: '@' + long, access: 'auto' },
    ]);
    for (let i = 0; i < 4; i++)
      b.hooks.push({ id: `hk-w${i}`, name: i ? `Webhook ${i + 1} with a name that is as long as eighty characters allow it to be` : 'Nightly build', botId, text: 'Look at the failure, find the commit that caused it, and tell me what to do. '.repeat(3), access: 'plan', on: i !== 2, perHour: 20, createdAt: now, count: i * 41, lastAt: i ? now - i * 600_000 : undefined, refused: i === 3 ? 17 : undefined });
  }
}

function view(m: Inside, b: Book, botId: string): P.BotChannels {
  return { botId, channels: clone(b.by.get(botId) ?? []), keystore: true };
}

export async function handle(m: Inside, method: P.Method, p: Record<string, unknown>, bots: P.Bot[]): Promise<unknown> {
  const b = book(m);
  const bot = (id: unknown) => {
    const x = bots.find((y) => y.id === id);
    if (!x) throw new EngineError('not-found', 'no such bot');
    seed(m, b, x.id, x.name);
    return x;
  };
  const changed = (botId: string) => m.emit('channels', { channels: view(m, b, botId) });
  switch (method) {
    case 'channel.lumi': {
      const q = p as P.Params<'channel.lumi'>;
      const x = bot(q.botId);
      const link = b.lumi ??= { bots: [] } as P.Reply<'channel.lumi'>;
      if (q.op === 'deliver' || q.op === 'decline') {
        if (!link.reports?.some(r => r.nonce === q.nonce && r.botId === q.botId)) throw bad('Expired report');
        link.reports = link.reports.filter(r => r.nonce !== q.nonce);
        return {bots: [], threadId:q.destination?.threadId, receipt: q.op === 'decline' ? 'Report declined.' : 'Sent to the thread you approved in Lumen.'};
      }
      if (q.op === 'local') return { linked:link.bots.some(b => b.id===x.id), bots:[],
        ...(q.nonce ? {reports:clone((link.reports ?? []).filter(r => r.botId===x.id && r.nonce===q.nonce))} : {}) };
      if (q.op === 'unlink') return b.lumi = { bots: [] };
      if (q.op === 'start') return b.lumi = { code: 'DEMO1234ABCD', bots: [] };
      if (q.op === 'get' && link.code) return b.lumi = { name:'demo', nonce:'demo', id:'42', bots:[] };
      if (q.op === 'confirm') { delete link.nonce; delete link.name; link.owner = 'demo'; link.autoReports=[]; }
      const i = link.bots.findIndex(y => y.id === x.id);
      if (link.owner && (q.op === 'add' || q.op === 'confirm') && i < 0) link.bots.push({ id:x.id, name:x.name, access:'plan' });
      if (link.owner) {
        link.styles = link.bots.filter(v=>q.op!=='remove'||v.id!==x.id).map(({id})=>({id,style:
          q.op==='style' && id===x.id && q.style ? clone(q.style) :
          link.styles?.find(v=>v.id===id)?.style ?? {preset:'Lumi',custom:'',length:'Short',humor:'Natural',emoji:'Natural',remember:false,memory:''}}));
      }
      if (i >= 0 && q.op === 'default') link.bots.unshift(...link.bots.splice(i,1));
      if (i >= 0 && (q.op === 'autoReports' || q.op === 'remove')) {
        link.autoReports = (link.autoReports ?? []).filter(id => id !== x.id);
        if (q.op === 'autoReports' && q.autoReports) link.autoReports.push(x.id);
      }
      if (i >= 0 && q.op === 'remove') link.bots.splice(i,1);
      if (i >= 0 && q.op === 'access' && q.access && q.access !== 'fullAccess') link.bots[i].access = q.access;
      return clone(link);
    }
    case 'channel.get':
      return view(m, b, bot(p.botId).id);
    case 'channel.put': {
      const q = p as unknown as P.ChannelPut;
      const x = bot(q.botId);
      if (q.access === 'fullAccess') throw bad("a channel's level is Plan, Auto-edit or Auto");
      if (q.approvals && q.kind === 'slack') throw bad('requests are answered from Telegram or Discord');
      if (q.appToken && q.kind !== 'slack') throw bad('only Slack takes an app-level token');
      const list = b.by.get(x.id) ?? [];
      let c = list.find((y) => y.kind === q.kind);
      if (!c) {
        c = { kind: q.kind, on: false, token: false, state: 'off', access: 'plan' };
        list.push(c);
        b.by.set(x.id, list);
      }
      if (q.token) {
        c.token = true;
        delete c.owner;
        c.handle = q.kind === 'telegram' ? '@lumi_helper_bot' : q.kind === 'discord' ? 'Lumi#4821' : '@lumi';
      }
      if (q.appToken) c.appToken = true;
      if (q.access) c.access = q.access;
      if (q.approvals !== undefined) c.approvals = q.approvals || undefined;
      if (q.unbind) delete c.owner;
      // r17-terms: her answer to a claim.
      if (q.confirm !== undefined) {
        if (!c.claim) throw new EngineError('bad-request', "nobody is waiting to be this bot's owner there");
        if (q.confirm) c.owner = c.claim;
        delete c.claim;
      }
      if (q.bind || q.token) {
        delete c.owner;
        delete c.claim;
        c.code = code();
        c.codeUntil = m.now() + 10 * 60_000;
      }
      if (q.on !== undefined) c.on = q.on;
      c.state = !c.on ? 'off' : !c.token || (c.kind === 'slack' && !c.appToken) ? 'failed' : c.owner ? 'ready' : 'binding';
      if (c.state === 'failed') c.problem = c.kind === 'slack' ? 'Give the bot token and the app-level token.' : "Give the bot's token.";
      else delete c.problem;
      if (c.on && !c.owner && !c.claim && !c.code) {
        c.code = code();
        c.codeUntil = m.now() + 10 * 60_000;
      }
      changed(x.id);
      return view(m, b, x.id);
    }
    case 'channel.remove': {
      const x = bot(p.botId);
      b.by.set(x.id, (b.by.get(x.id) ?? []).filter((c) => c.kind !== p.kind));
      changed(x.id);
      return view(m, b, x.id);
    }
    case 'hook.list':
      for (const x of bots) seed(m, b, x.id, x.name);
      return { hooks: clone(b.hooks), address: `http://127.0.0.1:${PORT}` };
    case 'hook.create': {
      const x = bot(p.botId);
      const name = String(p.name ?? '').trim();
      if (!name || name.length > 80) throw bad('a webhook has a name of 1 to 80 characters');
      if (!String(p.text ?? '').trim()) throw bad('say what to do when it is called');
      if (p.access === 'fullAccess') throw bad("a webhook's job runs at Plan, Auto-edit or Auto");
      const h: P.Hook = { id: `hk-${++n}`, name, botId: x.id, text: String(p.text).trim(), access: (p.access as P.Access) ?? 'plan', on: true, perHour: Number(p.perHour ?? 20), createdAt: m.now(), count: 0 };
      b.hooks.push(h);
      m.emit('hook', { hook: clone(h) });
      return { hook: clone(h), url: url(h.id) };
    }
    case 'hook.update': {
      const h = b.hooks.find((y) => y.id === p.id);
      if (!h) throw new EngineError('not-found', 'no such webhook');
      if (p.access === 'fullAccess') throw bad("a webhook's job runs at Plan, Auto-edit or Auto");
      for (const k of ['name', 'text', 'access', 'on', 'perHour'] as const) if (p[k] !== undefined) (h as unknown as Record<string, unknown>)[k] = p[k];
      m.emit('hook', { hook: clone(h) });
      return { hook: clone(h), ...(p.newAddress ? { url: url(h.id) } : {}) };
    }
    case 'hook.remove':
      b.hooks = b.hooks.filter((h) => h.id !== p.id);
      m.emit('hook.gone', { id: p.id as string });
      return {};
    case 'bot.repos': {
      const x = bot(p.id);
      if (Array.isArray(p.repos)) b.repos.set(x.id, p.repos as string[]);
      return { repos: [...(b.repos.get(x.id) ?? [])], prefix: x.name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 24) + '/' };
    }
  }
  throw bad(method);
}

/** A webhook's address with a made-up secret, as the engine gives it once. */
export function url(id: string): string {
  const s = Array.from({ length: 32 }, () => 'abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789'[Math.floor(Math.random() * 57)]).join('');
  return `http://127.0.0.1:${PORT}/hook/${id}/${s}`;
}
