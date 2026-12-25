// Round 19, lane addons-screens (docs/reports/R19-ADDONS-SCREENS.md): the safety lines of ADDONS.md §1 this lane
// keeps, each in a test named for its line, on the pure parts (the frame's policy and sandbox, the bridge's
// decisions, the template fields, the bundle's paths). The frame itself, inside a browser, is checks/r19screens.mjs.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { FRAME_CSP, FRAME_SANDBOX, bundlePath } from '../src/lib/addons/screens/frame-doc';
import { OPS, Refused, answer, fetched, netAllows, type FrameCtx } from '../src/lib/addons/screens/bridge';
import { fill } from '../src/lib/addons/screens/composer';
import type { AddonInfo, PartInfo, Permissions } from '../src/lib/addons/screens/contract';

const SRC = path.join(__dirname, '../src/lib/addons/screens');
const read = (f: string) => fs.readFileSync(path.join(SRC, f), 'utf8');

const part: PartInfo = { kind: 'pane', id: 'p', on: ['all'], active: true, entry: 'p.html' };
const addon = (granted: Permissions, over: Partial<AddonInfo> = {}): AddonInfo => ({
  installedAt: 0,
  updatedAt: 0,
  id: 'a',
  name: 'A',
  version: '1.0.0',
  description: '',
  author: 'Sam',
  licence: 'MIT',
  credits: [],
  origin: 'mine',
  hash: 'h',
  parts: [part],
  asked: granted,
  granted,
  enabled: true,
  devices: {},
  ...over,
});
type Call = { method: string; p: unknown };
function fakeApp(o: { guest?: boolean } = {}) {
  const calls: Call[] = [];
  const said: string[] = [];
  const shells = new Map([['t1', { id: 't1', title: 'One', projectId: 'p1', agentId: 'claude', run: 'idle', updatedAt: 2 }]]);
  const app = {
    guest: o.guest ? { owner: 'x' } : null,
    shells,
    detail: { id: 't1', entries: [{ id: 'e1', type: 'user', text: 'hi', at: 1 }] },
    project: (id?: string) => (id === 'p1' ? { name: 'Lumen' } : undefined),
    agentName: () => 'Claude Code',
    isBot: () => false,
    say: (t: string) => said.push(t),
    engine: {
      call: async (method: string, p: unknown) => (calls.push({ method, p }), { ok: true }),
      threadOpen: async () => ({ entries: [] }),
      threadClose: async () => {},
    },
  };
  return { app, calls, said };
}
const ctx = (granted: Permissions, o: { guest?: boolean } = {}, over: Partial<AddonInfo> = {}) => {
  const f = fakeApp(o);
  return { ...f, c: { app: f.app, addon: addon(granted, over), part, threadId: 't1' } as unknown as FrameCtx };
};
const refused = async (p: Promise<unknown>) => {
  try {
    await p;
    return false;
  } catch (e) {
    return e instanceof Refused;
  }
};

describe('ADDONS.md §1 safety lines (screens)', () => {
  it('safety_1_no_same_origin: the frame runs scripts and nothing else, under the contract’s policy', () => {
    expect(FRAME_SANDBOX).toBe('allow-scripts');
    expect(FRAME_CSP).toBe("default-src 'none'; script-src blob: 'unsafe-inline'; style-src blob: 'unsafe-inline'; img-src blob: data:; font-src blob: data:");
    const frame = read('AddonFrame.svelte');
    expect(frame).toContain('sandbox={FRAME_SANDBOX}');
    const el = frame.slice(frame.indexOf('<iframe'), frame.indexOf('></iframe>'));
    expect(el).not.toMatch(/allow-same-origin|allow-popups|allow-top-navigation|allow-forms|allow-modals|srcdoc=/);
    expect(el).toMatch(/allow=""/);
    // Every message is taken only from this frame's own window.
    expect(frame).toMatch(/if \(e\.source !== frame\.contentWindow\) return;/);
    // The page made from the bundle carries the policy first (before the kit, lumen.js and the add-on's own page).
    const doc = read('frame-doc.ts');
    expect(doc).toMatch(/for \(const n of \[charset, csp, ref, vp, kit, js\]\) add\(n\)/);
    expect(doc).toMatch(/querySelectorAll\('base, meta\[http-equiv\]'\)\.forEach\(\(n\) => n\.remove\(\)\)/);
  });
  it('safety_1_bundle_paths: a page names only its own bundle’s files; nothing climbs out or names an address', () => {
    expect(bundlePath('pane/index.html', 'style.css')).toBe('pane/style.css');
    expect(bundlePath('pane/index.html', './a/b.js')).toBe('pane/a/b.js');
    expect(bundlePath('pane/index.html', '../icon.svg')).toBe('icon.svg');
    expect(bundlePath('index.html', '../../etc/passwd')).toBeNull();
    expect(bundlePath('index.html', 'https://evil.example/x.js')).toBeNull();
    expect(bundlePath('index.html', '//evil.example/x.js')).toBeNull();
    expect(bundlePath('index.html', '/abs.js')).toBeNull();
    expect(bundlePath('index.html', 'javascript:alert(1)')).toBeNull();
  });
  it('safety_2_no_network: a screen reaches only the hosts it was granted, https only, through the engine', async () => {
    expect(netAllows(['api.vercel.com'], 'https://api.vercel.com/v1')).toBe(true);
    expect(netAllows(['api.vercel.com'], 'http://api.vercel.com/v1')).toBe(false);
    expect(netAllows(['api.vercel.com'], 'https://evil.com/?api.vercel.com')).toBe(false);
    expect(netAllows(['api.vercel.com'], 'https://user:pw@api.vercel.com/')).toBe(false);
    expect(netAllows(['*.sentry.io'], 'https://o1.sentry.io/x')).toBe(true);
    expect(netAllows(['*.sentry.io'], 'https://sentry.io/x')).toBe(false);
    expect(netAllows(['*.sentry.io'], 'https://evilsentry.io/x')).toBe(false);
    expect(netAllows([], 'https://a.com')).toBe(false);
    expect(netAllows(undefined, 'https://a.com')).toBe(false);
    const { c, calls } = ctx({});
    expect(await refused(answer(c, 'fetch', { url: 'https://a.com/' }))).toBe(true);
    expect(calls).toHaveLength(0);
    const g = ctx({ net: ['a.com'] });
    await answer(g.c, 'fetch', { url: 'https://a.com/x', headers: { A: 'b' } });
    expect(g.calls).toEqual([{ method: 'addon.fetch', p: { id: 'a', url: 'https://a.com/x', method: 'GET', headers: { A: 'b' }, body: null } }]);
    // The frame's own script never fetches: lumen.js has no fetch, socket or worker of its own.
    expect(read('lumen-js.ts')).not.toMatch(/\bfetch\(|XMLHttpRequest|WebSocket|new Worker|sendBeacon|EventSource/);
  });
  it('safety_4_never_allows: nothing a screen asks answers a request, changes access or adds an allow rule', async () => {
    expect([...OPS].sort()).toEqual(['call', 'fetch', 'notify', 'post', 'storage', 'thread.current', 'thread.open', 'thread.read', 'threads.list']);
    const { c, calls } = ctx({ threads: 'write', commands: true, notify: true, net: ['a.com'] });
    for (const op of ['pending.answer', 'thread.update', 'project.grant', 'access', 'allow', 'addon.allow', 'addon.secret', 'settings.set', 'thread.send'])
      expect(await refused(answer(c, op, { id: 'x' }))).toBe(true);
    expect(calls).toHaveLength(0);
    const bridge = read('bridge.ts');
    expect(bridge).not.toMatch(/pendingAnswer|'pending\.answer'|threadUpdate|'thread\.update'|'thread\.send'|addon\.allow|addon\.secret/);
  });
  it('safety_5_only_what_is_granted: threads only with threads; writing only with write; notify only with notify; never a secret', async () => {
    const scoped = ctx({ threads: 'write' }, {}, { project: 'different-project' });
    expect(await answer(scoped.c, 'threads.list', {})).toEqual([]);
    expect(await answer(scoped.c, 'thread.current', {})).toBeNull();
    for (const op of ['thread.open', 'thread.read', 'post']) {
      expect(await refused(answer(scoped.c, op, {id:'t1',threadId:'t1',text:'message'}))).toBe(true);
    }
    expect(scoped.calls).toHaveLength(0);
    const none = ctx({});
    for (const op of ['thread.current', 'threads.list', 'thread.read', 'post', 'notify']) expect(await refused(answer(none.c, op, { id: 't1', threadId: 't1', text: 'x', title: 'x' }))).toBe(true);
    const r = ctx({ threads: 'read' });
    expect(await answer(r.c, 'thread.current', null)).toMatchObject({ id: 't1', title: 'One', projectName: 'Lumen', agentName: 'Claude Code' });
    expect(await answer(r.c, 'threads.list', { limit: 5 })).toHaveLength(1);
    expect(await answer(r.c, 'thread.read', { id: 't1' })).toEqual([{ id: 'e1', type: 'user', text: 'hi', at: 1 }]);
    expect(await refused(answer(r.c, 'thread.read', { id: 'nope' }))).toBe(true);
    expect(await refused(answer(r.c, 'post', { threadId: 't1', text: 'x' }))).toBe(true);
    const w = ctx({ threads: 'write' });
    await answer(w.c, 'post', { threadId: 't1', text: 'hello' });
    expect(w.calls).toEqual([{ method: 'addon.post', p: { id: 'a', threadId: 't1', text: 'hello' } }]);
    // A thread's shell as a screen sees it: no access level, no folder, no environment.
    const sh = (await answer(r.c, 'thread.current', null)) as Record<string, unknown>;
    expect(Object.keys(sh).sort()).toEqual(['agentId', 'agentName', 'attention', 'change', 'done', 'id', 'projectId', 'projectName', 'run', 'title', 'updatedAt']);
    // Storage and calls are the frame's own add-on's, by the host's id, never one the frame names.
    await answer(r.c, 'storage', { op: 'get', key: 'k', id: 'someone-else' });
    await answer(r.c, 'call', { handler: 'go', args: { id: 'someone-else' } });
    expect(r.calls.map((x) => (x.p as { id: string }).id)).toEqual(['a', 'a']);
    expect(await refused(answer(r.c, 'call', { handler: 'a.b' }))).toBe(true);
    // Amendment 2 (5): thread.open needs threads: read, and opens only a thread that is there.
    const opened: string[] = [];
    const rc = { ...r.c, openThread: (id: string) => opened.push(id) } as FrameCtx;
    await answer(rc, 'thread.open', { id: 't1' });
    expect(opened).toEqual(['t1']);
    expect(await refused(answer(rc, 'thread.open', { id: 'nope' }))).toBe(true);
    expect(await refused(answer({ ...none.c, openThread: (id: string) => opened.push(id) } as FrameCtx, 'thread.open', { id: 't1' }))).toBe(true);
    expect(opened).toEqual(['t1']);
    // Nothing in the screens' code reads a secret's value.
    for (const f of ['bridge.ts', 'AddonFrame.svelte', 'lumen-js.ts', 'store.svelte.ts']) expect(read(f)).not.toMatch(/secret:|addon\.secret|\bsecrets\[/);
  });
  it('safety_6_no_guests: a guest gets nothing from the bridge and sees no add-on parts', async () => {
    const g = ctx({ threads: 'write', notify: true, net: ['a.com'] }, { guest: true });
    for (const op of OPS) expect(await refused(answer(g.c, op, { id: 't1', threadId: 't1', text: 'x', title: 'x', url: 'https://a.com', op: 'get', key: 'k', handler: 'h' }))).toBe(true);
    expect(g.calls).toHaveLength(0);
    expect(read('live.svelte.ts')).toMatch(/if \(app\.guest\) return \[\];/);
    expect(read('live.svelte.ts')).toMatch(/if \(app\.guest\) return false;/);
    expect(read('AddonCard.svelte')).toMatch(/if \(app\.guest\) return WAS\.guest;/);
  });
  it('safety_7_imported_screens_only: an imported add-on with nothing granted may draw but reads nothing', async () => {
    const i = ctx({}, {}, { origin: 'imported', asked: { threads: 'read', net: ['a.com'] } });
    for (const op of ['thread.current', 'threads.list', 'post', 'fetch', 'notify']) expect(await refused(answer(i.c, op, { url: 'https://a.com', title: 't', threadId: 't1', text: 'x' }))).toBe(true);
    // What it asked for is not what it has: the bridge reads `granted`, never `asked`.
    expect(read('bridge.ts')).not.toMatch(/\.asked\b/);
  });
  it('an add-on switched off, or a part that is not active, answers nothing', async () => {
    const off = ctx({ threads: 'read' }, {}, { enabled: false });
    expect(await refused(answer(off.c, 'thread.current', null))).toBe(true);
    const f = fakeApp();
    const inactive = { app: f.app, addon: addon({ threads: 'read' }), part: { ...part, active: false, why: 'needs net' }, threadId: 't1' } as unknown as FrameCtx;
    expect(await refused(answer(inactive, 'thread.current', null))).toBe(true);
  });
});

describe('fetch answers (Amendment 2, 4)', () => {
  it('are text when they decode as UTF-8, else the engine’s base64', () => {
    const b64 = (s: string) => btoa(String.fromCharCode(...new TextEncoder().encode(s)));
    expect(fetched({ status: 200, headers: { a: 'b' }, body: b64('{"ok":"héllo"}') })).toEqual({ status: 200, headers: { a: 'b' }, body: '{"ok":"héllo"}', base64: false });
    const bin = btoa(String.fromCharCode(0xff, 0xfe, 0x00, 0x81));
    expect(fetched({ status: 200, headers: {}, body: bin })).toEqual({ status: 200, headers: {}, body: bin, base64: true });
  });
});

describe('templates', () => {
  it('fills the four fields and leaves the rest', () => {
    const { app } = fakeApp();
    const out = fill(app as never, 't1', 'For {{project.name}} ({{thread.title}}) on {{date}}: {{args}} {{other}}', 'go');
    expect(out).toMatch(/^For Lumen \(One\) on \d{4}-\d{2}-\d{2}: go \{\{other\}\}$/);
    expect(fill(app as never, undefined, '{{thread.title}}|{{project.name}}', '')).toBe('|');
  });
});

describe('the theme kit (Amendment 1)', () => {
  it('gives plain HTML Lumen’s look from tokens only', () => {
    const kit = read('kit.ts');
    const base = kit.slice(kit.indexOf('export const BASE_CSS'));
    for (const el of ['body{', 'h1,h2,h3', 'button{', 'button.primary', 'input:not(', 'select{', 'textarea{', 'input[type=checkbox]', 'table{', 'pre{', 'hr{', 'details{', 'progress', 'scrollbar', ':focus-visible', '::selection', 'lumen-icon']) expect(base).toContain(el);
    // No colour of its own: every colour is a token.
    expect(base.replace(/var\(--[a-z0-9-]+\)/g, '')).not.toMatch(/#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/i);
    expect(kit).toMatch(/'--font-sans'/);
    expect(kit).toMatch(/'--radius'/);
  });
  it('lumen.js replaces the kit in place and redraws its icons, and never reloads', () => {
    const js = read('lumen-js.ts');
    expect(js).toMatch(/getElementById\('lumen-kit'\)/);
    expect(js).toMatch(/st\.textContent = d\.kit/);
    expect(js).toMatch(/emit\('theme', d\.theme\)/);
    expect(js).not.toMatch(/location\.reload|location\.href\s*=/);
    expect(js).toMatch(/customElements\.define\('lumen-icon'/);
  });
});
