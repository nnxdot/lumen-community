// Round 19's join: the ONE stand-in for the engine's add-on methods (ADDONS.md §4) in the browser build, answering in
// lane addons-core's shapes (`../../addons/types.ts`, as the real engine does), which every add-on checker drives
// (r19screens, r19manage, r19phone, r19gallery's frames). Made from lane manage's stand-in, with lane screens' files,
// logic answers, proxy, storage and posts, and each lane's data as a scene (`addons-scenes.ts`). It keeps the safety
// lines the screens rely on: a guest gets none and may call nothing (§1.6); a file's add-on comes with nothing granted
// (§1.7); nothing is granted that wasn't asked; a version that asks for more is held (§1.8); a secret is set and never
// read back or exported (§1.5); `pending.answer` can put an install card away but never allow one; `addon.fetch` never
// reaches the network (a granted host gets a made-up answer).
// `?addons=` picks a scene, and only then does the mock say it has add-ons: demo (lane screens'), manage (lane
// manage's), phone (lane phone's), worst (long words, every permission, 50 add-ons), none (no add-ons).
import type * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { AddonExample, AddonInfo, AddonPending, PartInfo, PartKind, Permissions } from '../../addons-manage/standin';
import type { MockThread, World } from './world';
import { phoneScene, screensScene, type Stand } from './addons-scenes';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  opts: { guest?: boolean };
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
}
type Store = { list: AddonInfo[]; examples: AddonInfo[]; looksKept: string[]; secrets: Map<string, string>; pendings: Map<string, AddonPending>; calls: { method: string; params: unknown }[]; files: Map<string, Record<string, string>>; kv: Map<string, Map<string, unknown>>; told: boolean };

const THIS = 'dev-this';
const PHONE = 'dev-pixel';
export const scene = (): string => (typeof location !== 'undefined' ? (new URLSearchParams(location.search).get('addons') ?? '') : '');
const LOGIC: PartKind[] = ['badge', 'usage', 'hook', 'tools', 'notify-action'];
const part = (kind: PartKind, id: string, extra: Partial<PartInfo> = {}): PartInfo => ({ kind, id, on: ['all'], active: true, ...extra });

function info(a: Partial<AddonInfo> & Pick<AddonInfo, 'id' | 'name'>): AddonInfo {
  return { version: '1.0.0', origin: 'mine', hash: `h-${a.id}-${a.version ?? '1.0.0'}`, parts: [], asked: {}, granted: {}, enabled: true, devices: { [THIS]: { name: 'This computer', on: true }, [PHONE]: { name: 'Pixel 9', on: true } }, credits: [], installedAt: 0, updatedAt: 0, ...a };
}

function demo(): AddonInfo[] {
  return [
    info({ id: 'standup', name: 'Standup', description: "Writes today's standup from your threads.", author: 'Sam', licence: 'MIT', icon: 'icon:calendar-clock', parts: [part('command', 'standup', { name: 'standup', on: ['computer', 'phone'] }), part('template', 'week', { title: 'This week so far' })], asked: { threads: 'read' }, granted: { threads: 'read' } }),
    info({
      id: 'deploy-status',
      name: 'Deploy status',
      origin: 'agent',
      description: 'Shows whether the last deploy of this project went out, and its address.',
      author: 'Claude Code',
      licence: 'MIT',
      icon: 'icon:server',
      logic: true,
      parts: [part('pane', 'status', { title: 'Deploys', on: ['computer', 'fold'] }), part('badge', 'state', { on: ['computer'] }), part('notify-action', 'open', { title: 'Open the deploy', on: ['phone'] })],
      asked: { net: ['api.vercel.com'], secrets: ['VERCEL_TOKEN'], notify: true },
      granted: { net: ['api.vercel.com'], secrets: ['VERCEL_TOKEN'], notify: true },
      secretsSet: [],
      devices: { [THIS]: { name: 'This computer', on: true }, [PHONE]: { name: 'Pixel 9', on: false } },
      held: { version: '1.1.0', hash: 'h-deploy-1.1.0', adds: ['commands', 'events:turn.finished', 'part:hook'], asked: { net: ['api.vercel.com'], secrets: ['VERCEL_TOKEN'], notify: true, commands: true, events: ['turn.finished'] } },
      credits: [{ for: 'icons', name: 'Solar', author: '480 Design', licence: 'CC-BY-4.0' }],
    }),
    info({ id: 'warm-night', name: 'Warm night', description: 'A dark theme in warm browns, carried as an add-on.', author: 'Sam', licence: 'CC-BY-4.0', icon: 'icon:moon', parts: [part('look', 'night', { title: 'Warm night' })] }),
    info({
      id: 'sentry-tail',
      name: 'Sentry errors',
      origin: 'imported',
      description: "The newest errors from your project's Sentry, beside the thread.",
      author: 'Sam',
      licence: 'Apache-2.0',
      logic: true,
      parts: [part('pane', 'errors', { title: 'Errors', on: ['computer'] }), part('badge', 'count', { active: false, why: 'it needs Reach a website, not granted' })],
      asked: { net: ['*.sentry.io'], threads: 'read', secrets: ['SENTRY_TOKEN'] },
      granted: {},
    }),
  ];
}
function worst(): AddonInfo[] {
  const long = 'An add-on with a name forty letters long';
  const all: Permissions = {
    threads: 'write',
    net: ['api.vercel.com', '*.sentry.io', 'hooks.slack.com', 'api.github.com', 'example.org'],
    files: [
      { project: '*', path: 'logs/**', mode: 'read' },
      { project: 'a-project-with-an-extremely-long-name-indeed', path: 'src/generated/very/deep/folder/**/*.ts', mode: 'write' },
    ],
    commands: true,
    notify: true,
    secrets: ['A_SECRET_WITH_A_VERY_LONG_NAME_INDEED_1234', 'TOKEN'],
    events: ['turn.finished', 'turn.failed', 'request.waiting', 'file.changed', 'schedule'],
  };
  const big = info({
    id: 'worst-case',
    name: long.slice(0, 40),
    origin: 'agent',
    version: '12.345.6789',
    description: 'A description that runs on and on, as some agents write them, to see that it wraps and never pushes a key off the edge of the page or the card it sits in. '.repeat(2),
    author: 'An agent with a very long name of its own',
    licence: 'Apache-2.0 OR MIT',
    logic: true,
    parts: (['pane', 'card', 'command', 'template', 'badge', 'usage', 'hook', 'tools', 'notify-action', 'share', 'look'] as PartKind[]).map((k, i) => part(k, `${k}-${i}`, { title: `${k} with a long title of its own number ${i}`, name: `a-very-long-command-name-${i}`, active: i % 3 !== 0, why: i % 3 === 0 ? 'it needs a permission that is not granted' : undefined })),
    asked: all,
    granted: { threads: 'read', notify: true },
    held: { version: '13.0.0', hash: 'h-w13', adds: ['commands', 'files:*:logs/**:read', 'part:tools', 'part:share'], asked: all },
    credits: Array.from({ length: 6 }, (_, i) => ({ for: 'code' as const, name: `a library with a long name ${i}`, author: 'Someone Somewhere', licence: 'MIT' })),
  });
  const more = Array.from({ length: 49 }, (_, i) => info({ id: `addon-${i}`, name: `Add-on number ${i + 1}`, description: 'One of many.', parts: [part('pane', 'p')], origin: i % 3 === 0 ? 'imported' : 'mine' }));
  return [big, ...more];
}

function examples(): AddonInfo[] {
  const ex = (a: Partial<AddonInfo> & Pick<AddonInfo, 'id' | 'name'>, _installed = false): AddonInfo => info({ ...a, granted: {} });
  return [
    ex({ id: 'standup', name: 'Standup', description: "A /standup command that writes today's standup from your threads.", icon: 'icon:calendar-clock', parts: [part('command', 'standup', { name: 'standup' })], asked: { threads: 'read' } }, true),
    ex({ id: 'today', name: 'Today', description: "A pane of today's threads, and what each is waiting on.", icon: 'icon:inbox', parts: [part('pane', 'today', { title: 'Today', scope: 'global' } as Partial<PartInfo>)], asked: { threads: 'read' } }),
    ex({ id: 'checklist', name: 'Checklist', description: 'Draws a checklist an agent writes in a reply as boxes you can tick.', icon: 'icon:list-checks', parts: [part('card', 'list', { title: 'Checklist' })] }),
    ex({ id: 'run-tests', name: 'Run tests', description: "Runs the project's tests when a turn finishes, and says how it went.", icon: 'icon:play', logic: true, parts: [part('hook', 'after', { on: ['computer'] })], asked: { commands: true, notify: true, events: ['turn.finished'] } }),
    ex({ id: 'deploy', name: 'Deploy status', description: 'A pane with your last deploy. You choose the website it may reach.', icon: 'icon:server', logic: true, parts: [part('pane', 'status', { title: 'Deploys' })], asked: { secrets: ['DEPLOY_TOKEN'] } }),
    ex({ id: 'openrouter', name: 'OpenRouter credit', description: 'How much OpenRouter credit is left, beside your agents\' usage.', icon: 'icon:zap', logic: true, parts: [part('usage', 'credit', { title: 'OpenRouter' })], asked: { net: ['openrouter.ai'], secrets: ['OPENROUTER_KEY'] } }),
  ];
}

const stores = new WeakMap<object, Store>();
function storeOf(x: Inside): Store {
  let s = stores.get(x);
  if (!s) {
    const sc = scene();
    const stands: Stand[] = sc === 'demo' ? screensScene() : sc === 'phone' ? phoneScene() : [];
    const list = sc === 'none' ? [] : sc === 'worst' ? worst() : stands.length ? stands.map((x) => x.info) : demo();
    s = { list, examples: examples(), secrets: new Map(), pendings: new Map(), calls: [], looksKept: [], files: new Map(stands.map((x) => [x.info.id, x.files])), kv: new Map(), told: false };
    stores.set(x, s);
    (globalThis as { __lumenAddonsMock?: Store }).__lumenAddonsMock = s;
  }
  return s;
}

/** What is granted can never be more than what was asked: each key only as asked, each list only of what was asked. */
function within(asked: Permissions, grant: Permissions): Permissions {
  const out: Permissions = {};
  if (grant.threads && asked.threads) out.threads = asked.threads === 'write' ? grant.threads : 'read';
  for (const k of ['net', 'secrets', 'events'] as const) {
    const g = (grant[k] as string[] | undefined)?.filter((v) => (asked[k] as string[] | undefined)?.includes(v));
    if (g?.length) (out as Record<string, unknown>)[k] = g;
  }
  const files = grant.files?.filter((f) => asked.files?.some((a) => a.project === f.project && a.path === f.path && (a.mode === f.mode || f.mode === 'read')));
  if (files?.length) out.files = files;
  if (grant.commands && asked.commands) out.commands = true;
  if (grant.notify && asked.notify) out.notify = true;
  if (grant.logic && asked.logic) out.logic = true;
  return out;
}
/** A part that needs a permission not granted is off, and says why. */
function settle(a: AddonInfo): AddonInfo {
  const g = a.granted;
  const anyNeed = LOGIC.length && Object.keys(a.asked).some((k) => !(k in g));
  return {
    ...a,
    parts: a.parts.map((p) => {
      // A screens part runs with nothing granted; a scene's data may say one is off (as the engine would, with why).
      if (!LOGIC.includes(p.kind)) return p.active === false ? p : { ...p, active: true, why: undefined };
      if (a.origin === 'imported' && !Object.keys(g).length) return { ...p, active: false, why: 'it came from a file: grant a permission first' };
      if (anyNeed && p.kind === 'hook' && !g.commands && a.asked.commands) return { ...p, active: false, why: 'it needs Run commands, not granted' };
      if (p.kind === 'hook' && a.asked.events?.length && !g.events?.length) return { ...p, active: false, why: 'it needs Know when things happen, not granted' };
      if ((p.kind === 'badge' || p.kind === 'usage') && a.asked.net?.length && !g.net?.length) return { ...p, active: false, why: 'it needs Reach a website, not granted' };
      return { ...p, active: true, why: undefined };
    }),
  };
}
const kindsOf = (a: { parts: PartInfo[] }) => new Set(a.parts.map((p) => p.kind));

/** An install card in core's shape: the flat fields beside `addon`, the new version with nothing granted. */
function pendingOf(a: AddonInfo, threadId: string, from?: string): AddonPending {
  return { type: 'addon', id: `addp-${Math.random().toString(36).slice(2, 8)}`, threadId, at: Date.now(), addonId: a.id, name: a.name, version: a.version, hash: a.hash, description: a.description, parts: a.parts, asked: a.asked, addon: a, ...(from ? { from } : {}) };
}

const b64 = (t: string) => btoa(String.fromCharCode(...new TextEncoder().encode(t)));

/** Lane screens' scene: the figures its stand-in logic "gives", badges on the first threads and one meter. */
function tell(x: Inside) {
  const ids = [...x.threads.keys()].slice(0, 6);
  ids.forEach((threadId, i) => i % 2 === 0 && x.emit('addon.badge' as P.EventName, { addonId: 'deploy', partId: 'state', threadId, text: i === 2 ? 'Failed' : 'Live', tone: i === 2 ? 'bad' : 'ok' } as never));
  x.emit('addon.usage' as P.EventName, { addonId: 'deploy', partId: 'credit', used: 12.4, limit: 20, unit: 'USD', resetsAt: Date.now() + 5 * 86_400_000 } as never);
}

function fromManifest(m: Record<string, unknown>, origin: AddonInfo['origin']): AddonInfo {
  const parts = ((m.parts as Record<string, unknown>[]) ?? []).map((p) => part(p.kind as PartKind, String(p.id), { ...(p as Partial<PartInfo>), on: (p.on as PartInfo['on']) ?? ['all'] }));
  return info({ id: String(m.id), name: String(m.name), version: String(m.version ?? '1.0.0'), description: m.description as string, author: m.author as string, licence: m.licence as string, credits: (m.credits as AddonInfo['credits']) ?? [], icon: m.icon as string, origin, logic: typeof m.logic === 'string', parts, asked: { ...((m.permissions as Permissions) ?? {}), ...(typeof m.logic === 'string' ? { logic: true } : {}) }, granted: {} });
}
function check(m: unknown, files: Record<string, string> | undefined): { field: string; problem: string }[] {
  const out: { field: string; problem: string }[] = [];
  const o = (m ?? {}) as Record<string, unknown>;
  if (o.format !== 'lumen-addon/1') out.push({ field: 'format', problem: 'must be "lumen-addon/1"' });
  if (typeof o.id !== 'string' || !/^[a-z0-9-]{2,40}$/.test(o.id)) out.push({ field: 'id', problem: 'must be 2 to 40 small letters, digits or -' });
  if (typeof o.name !== 'string' || !o.name.length || o.name.length > 40) out.push({ field: 'name', problem: 'must be 1 to 40 characters' });
  if (typeof o.version !== 'string' || !/^\d+\.\d+\.\d+/.test(o.version)) out.push({ field: 'version', problem: 'must be a version like 1.0.0' });
  if (!Array.isArray(o.parts) || !o.parts.length) out.push({ field: 'parts', problem: 'needs at least one part' });
  for (const [i, p] of ((o.parts as Record<string, unknown>[]) ?? []).entries()) {
    const k = p.kind as string;
    if (!['pane', 'card', 'command', 'template', 'badge', 'usage', 'hook', 'tools', 'notify-action', 'share', 'look'].includes(k)) out.push({ field: `parts[${i}].kind`, problem: `"${k}" is not a kind of part` });
    if (LOGIC.includes(k as PartKind) && typeof o.logic !== 'string') out.push({ field: `parts[${i}]`, problem: 'needs logic.js' });
    if (typeof p.entry === 'string' && files && !(p.entry in files)) out.push({ field: `parts[${i}].entry`, problem: `${p.entry} is not in the bundle` });
  }
  for (const h of ((o.permissions as Permissions | undefined)?.net ?? [])) if (/^https?:|\//.test(h)) out.push({ field: 'permissions.net', problem: `"${h}" must be a host name alone` });
  return out;
}

export async function handle(x: Inside, method: string, p: Record<string, unknown>): Promise<unknown> {
  const s = storeOf(x);
  s.calls.push({ method, params: method === 'addon.secret' ? { ...p, value: '•' } : p });
  // A guest gets none, and may call nothing (ADDONS.md §1.6).
  if (x.opts.guest) {
    if (method === 'addons.list') return { addons: [] };
    throw new EngineError('unauthorized', 'Add-ons are the owner’s.');
  }
  const find = (id: unknown) => {
    const a = s.list.find((y) => y.id === id);
    if (!a) throw new EngineError('not-found', `no add-on ${String(id)}`);
    return a;
  };
  const put = (a: AddonInfo) => {
    a = settle(a);
    s.list = s.list.some((y) => y.id === a.id) ? s.list.map((y) => (y.id === a.id ? a : y)) : [...s.list, a];
    x.emit('addons' as P.EventName, {} as never);
    return a;
  };
  switch (method) {
    case 'addons.list':
      if (scene() === 'demo' && !s.told) {
        s.told = true;
        setTimeout(() => tell(x), 30);
      }
      return { addons: s.list.map(settle), device: THIS };
    case 'addons.examples':
      // AddonInfo-like summaries (Amendment 2.1).
      return { examples: s.examples.map(({ id, name, version, description, icon, parts, asked, logic, author, licence }) => ({ id, name, version, description, icon, parts, asked, logic, author, licence, installed: s.list.some((a) => a.id === id) }) as AddonExample) };
    case 'addon.check': {
      const problems = check(p.manifest, p.files as Record<string, string>);
      return { ok: !problems.length, problems };
    }
    case 'addon.manage': {
      const a = find(p.id);
      if (p.current !== a.hash) throw new EngineError('conflict', 'Add-on changed');
      if (typeof p.project === 'string') return { addon: put({ ...a, project: p.project || undefined }) };
      const hash = String(p.restore);
      const version = a.history?.[hash];
      if (!version) throw new EngineError('not-found', 'No such version');
      const history = { ...a.history, [a.hash]: a.version };
      delete history[hash];
      return { addon: put({ ...a, hash, version, history }) };
    }
    case 'addon.install': {
      const f = (p.file ?? {}) as { format?: string; manifest?: Record<string, unknown>; files?: Record<string, string> };
      const problems = f.format === 'lumen-addon-file/1' ? check(f.manifest, f.files) : [{ field: 'format', problem: 'not a Lumen add-on file' }];
      if (problems.length) throw new EngineError('bad-request', problems.map((q) => `${q.field}: ${q.problem}`).join('; '));
      if (s.list.length >= 50) throw new EngineError('conflict', 'You have 50 add-ons, the most Lumen keeps.');
      // From a file: screens only, nothing granted, whatever the file says (ADDONS.md §1.7).
      return { addon: put({ ...fromManifest(f.manifest!, 'imported'), granted: {} }) };
    }
    case 'addon.example': {
      // As the engine does: an install card (in a thread, or "" for Settings) with nothing granted; only addon.allow
      // with its id and version installs it (Amendment 2.1).
      const e = s.examples.find((y) => y.id === p.id);
      if (!e) throw new EngineError('not-found', `no example ${String(p.id)}`);
      const pd = pendingOf({ ...e, origin: 'mine', granted: {} }, String(p.threadId ?? ''));
      s.pendings.set(pd.id, pd);
      return { pending: pd };
    }
    case 'addon.write': {
      const problems = check(p.manifest, p.files as Record<string, string>);
      if (problems.length) return { ok: false, problems };
      const t = x.threads.get(String(p.threadId));
      if (!t) throw new EngineError('not-found', 'no thread');
      const m = p.manifest as Record<string, unknown>;
      const was = s.list.find((a) => a.id === m.id);
      const pd = pendingOf(fromManifest(m, was?.origin ?? 'agent'), t.shell.id, was?.version);
      if (p.files) s.files.set(String(m.id), { 'addon.json': b64(JSON.stringify(m)), ...(p.files as Record<string, string>) });
      s.pendings.set(pd.id, pd);
      t.pending.push(pd as unknown as P.Pending);
      t.shell = { ...t.shell, run: 'waiting', attention: { kind: 'addon', at: pd.at, pendingId: pd.id, detail: `Add ${pd.addon.name}` } };
      x.emit('pending', { threadId: t.shell.id, pending: pd as unknown as P.Pending });
      x.emit('shell', { thread: t.shell });
      return { pendingId: pd.id };
    }
    case 'addon.allow': {
      const grant = (p.grant ?? {}) as Permissions;
      // An install card's add-on, or its update.
      const pd = [...s.pendings.values()].find((y) => y.addon.id === p.id && y.addon.version === p.version);
      if (pd) {
        s.pendings.delete(pd.id);
        const t = x.threads.get(pd.threadId);
        if (t) {
          t.pending = t.pending.filter((y) => y.id !== pd.id);
          t.shell = { ...t.shell, run: 'idle', attention: { kind: 'none', at: Date.now() } };
          x.emit('pending.gone', { threadId: t.shell.id, id: pd.id, outcome: 'allowed' });
          x.emit('shell', { thread: t.shell });
        }
        const old = s.list.find((a) => a.id === pd.addon.id);
        return { addon: put({ ...pd.addon, origin: old?.origin ?? pd.addon.origin, devices: old?.devices ?? pd.addon.devices, held: undefined, granted: within(pd.addon.asked, grant) }) };
      }
      const a = find(p.id);
      if (a.held && a.held.version === p.version) {
        const asked = a.held.asked ?? a.asked;
        return { addon: put({ ...a, version: a.held.version, hash: a.held.hash, asked, held: undefined, parts: a.held.adds.some((y) => y === 'part:hook') && !kindsOf(a).has('hook') ? [...a.parts, part('hook', 'after', { on: ['computer'] })] : a.parts, granted: within(asked, grant) }) };
      }
      if (a.version !== p.version) throw new EngineError('conflict', `version ${String(p.version)} is not the one installed`);
      return { addon: put({ ...a, granted: within(a.asked, grant) }) };
    }
    case 'addon.enable': {
      const a = find(p.id);
      const dev = p.device as string | undefined;
      const ds = a.devices ?? {};
      if (!dev || dev === 'all') return { addon: put({ ...a, enabled: !!p.enabled, ...(dev === 'all' ? { devices: Object.fromEntries(Object.entries(ds).map(([k, d]) => [k, { ...d, on: !!p.enabled }])) } : {}) }) };
      return { addon: put({ ...a, devices: { ...ds, [dev]: { name: ds[dev]?.name ?? 'A paired device', on: !!p.enabled } } }) };
    }
    case 'addon.revoke': {
      const a = find(p.id);
      const g = { ...a.granted };
      delete g[String(p.permission).split(':')[0] as keyof Permissions];
      return { addon: put({ ...a, granted: g }) };
    }
    case 'addon.remove': {
      const gone = find(p.id);
      // Amendment 2.3: keepLooks (default true) keeps the themes its look parts put in the store.
      if (p.keepLooks !== false && gone.parts.some((y) => y.kind === 'look')) s.looksKept.push(gone.id);
      s.list = s.list.filter((a) => a.id !== p.id);
      for (const k of [...s.secrets.keys()]) if (k.startsWith(`${String(p.id)}/`)) s.secrets.delete(k);
      x.emit('addons' as P.EventName, {} as never);
      return {};
    }
    case 'addon.export': {
      const a = find(p.id);
      // Origin dropped, secrets never in it.
      const manifest: Record<string, unknown> = { format: 'lumen-addon/1', id: a.id, name: a.name, version: a.version, description: a.description, author: a.author, licence: a.licence, credits: a.credits, icon: a.icon, ...(a.logic ? { logic: 'logic.js' } : {}), parts: a.parts.map(({ kind, id, on, title, name }) => ({ kind, id, on, title, name })), permissions: a.asked };
      return { file: { format: 'lumen-addon-file/1', manifest, files: { 'addon.json': btoa(JSON.stringify(manifest)) } } };
    }
    case 'addon.secret': {
      const a = find(p.id);
      const name = String(p.name);
      if (!a.granted.secrets?.includes(name)) throw new EngineError('unauthorized', `${name} is not one of its granted secrets`);
      s.secrets.set(`${a.id}/${name}`, String(p.value ?? ''));
      return { addon: put({ ...a, secretsSet: [...new Set([...(a.secretsSet ?? []), name])] }) };
    }
    case 'addon.files': {
      const a = find(p.id);
      if (p.hash !== a.hash) throw new EngineError('conflict', 'that version is gone');
      return { files: s.files.get(a.id) ?? {} };
    }
    case 'addon.call': {
      const a = find(p.id);
      // Lane screens' Standup: a handler's answer written here (the mock runs no script); the engine answers `{value}`.
      if (a.id === 'standup' && p.handler === 'summary') {
        const g = (p.args ?? {}) as { threadId?: string; args?: string };
        const t = g.threadId ? x.threads.get(g.threadId) : undefined;
        return { value: `Sum up “${t?.shell.title ?? 'this thread'}” in five lines${g.args ? `, about ${g.args}` : ''}.` };
      }
      throw new EngineError('not-found', `no handler ${String(p.handler)}`);
    }
    case 'addon.fetch': {
      const a = find(p.id);
      const host = (() => {
        try {
          return new URL(String(p.url)).hostname;
        } catch {
          return '';
        }
      })();
      if (!a.granted.net?.includes(host)) throw new EngineError('unauthorized', `not granted: ${host}`);
      return { status: 200, headers: { 'content-type': 'application/json' }, body: b64('{"data":{"usage":12.4,"limit":20}}') };
    }
    case 'addon.storage': {
      const a = find(p.id);
      let st = s.kv.get(a.id);
      if (!st) s.kv.set(a.id, (st = new Map()));
      const key = String(p.key ?? '');
      if (p.op === 'get') return { value: st.get(key) ?? null };
      if (p.op === 'set') return (st.set(key, p.value), {});
      if (p.op === 'delete') return (st.delete(key), {});
      return { keys: [...st.keys()] };
    }
    case 'addon.post': {
      const a = find(p.id);
      if (a.granted.threads !== 'write') throw new EngineError('unauthorized', 'threads: write is not granted');
      return { entryId: `e-addon-${Date.now()}` };
    }
    case 'pending.answer': {
      const pd = s.pendings.get(String(p.id));
      if (!pd) throw new EngineError('not-found', 'no such card');
      // Only addon.allow adds an add-on: an answer to its card may only put it away.
      if (p.decision !== 'deny') throw new EngineError('unauthorized', 'An add-on is added only by Allow on its card.');
      s.pendings.delete(pd.id);
      const t = x.threads.get(pd.threadId);
      if (t) {
        t.pending = t.pending.filter((y) => y.id !== pd.id);
        t.shell = { ...t.shell, run: 'idle', attention: { kind: 'none', at: Date.now() } };
        x.emit('pending.gone', { threadId: t.shell.id, id: pd.id, outcome: 'denied' });
        x.emit('shell', { thread: t.shell });
      }
      return {};
    }
  }
  throw new EngineError('not-found', `no method ${method}`);
}
