// Round 19, lane addons-screens (ADDONS.md §5, §1.2, §1.4, §1.5, §1.6): the host side of the screen bridge. A frame's
// message reaches here only after AddonFrame has checked that it came from that frame (`event.source`); this decides
// what the add-on may have, from its grants, and asks the engine for the rest. What it never does: answer a request,
// change an access level, read a secret, a sign-in or another add-on's storage, or act for a guest. There is no way to
// name another add-on: every call is the frame's own add-on.
import type { App } from '../../state/app.svelte';
import type { AddonInfo, PartInfo, Permissions } from './contract';

export class Refused extends Error {}

/** The only things a screen can ask (§5). Anything else is refused by name. */
export const OPS = ['thread.current', 'threads.list', 'thread.read', 'thread.open', 'post', 'call', 'fetch', 'storage', 'notify'] as const;
export type Op = (typeof OPS)[number];
/** What a frame may tell without an answer. */
export const TELLS = ['ready', 'height', 'resize', 'pane.open'] as const;

export interface FrameCtx {
  app: App;
  addon: AddonInfo;
  part: PartInfo;
  /** The thread the pane or card is in (a global pane: the one on screen, if any). */
  threadId?: string | null;
  /** lumen.thread.open: shows a thread as a row's press does (AddonFrame gives it). */
  openThread?: (id: string) => void;
}

/** Amendment 2 (4): an answer as a screen gets it: `body` as text when it is UTF-8 (`base64: false`), else the engine's
 *  base64 as it came (`base64: true`). */
export function fetched(r: unknown): { status: number; headers: Record<string, string>; body: string; base64: boolean } {
  const o = (r ?? {}) as { status?: unknown; headers?: unknown; body?: unknown };
  const status = Number(o.status) || 0;
  const headers = o.headers && typeof o.headers === 'object' ? (o.headers as Record<string, string>) : {};
  const b = typeof o.body === 'string' ? o.body : '';
  try {
    const s = atob(b);
    const u = new Uint8Array(s.length);
    for (let i = 0; i < s.length; i++) u[i] = s.charCodeAt(i);
    return { status, headers, body: new TextDecoder('utf-8', { fatal: true }).decode(u), base64: false };
  } catch {
    return { status, headers, body: b, base64: true };
  }
}

/** A host an https URL names, if `net` grants it (`api.x.com`, `*.x.com`: a sub-domain of x.com, never x.com itself). */
export function netAllows(net: string[] | undefined, url: string): boolean {
  if (!net?.length) return false;
  let u: URL;
  try {
    u = new URL(url);
  } catch {
    return false;
  }
  if (u.protocol !== 'https:' || u.username || u.password) return false;
  const h = u.hostname.toLowerCase();
  return net.some((g) => {
    const p = g.toLowerCase().trim();
    if (p.startsWith('*.')) return h.endsWith(p.slice(1)) && h.length > p.length - 1;
    return h === p;
  });
}

const canRead = (g: Permissions) => g.threads === 'read' || g.threads === 'write';
const SIZE = 256 * 1024;
const tooBig = (v: unknown) => {
  try {
    return JSON.stringify(v ?? null).length > SIZE;
  } catch {
    return true;
  }
};

/** A thread's shell as a screen may see it: what the list shows, never its folder's secrets or its access. */
function shellOf(app: App, id: string) {
  const s = app.shells.get(id);
  if (!s) return null;
  return { id: s.id, title: s.title, projectId: s.projectId ?? null, projectName: app.project(s.projectId)?.name ?? null, agentId: s.agentId, agentName: app.agentName(s.agentId), run: s.run, done: !!s.done, attention: s.attention ? { kind: s.attention.kind, ...(s.attention.detail ? { detail: s.attention.detail } : {}), ...(s.attention.tool ? { tool: s.attention.tool } : {}) } : { kind: 'none' }, change: s.change ?? null, updatedAt: s.updatedAt };
}

type Entry = { id: string; type: string; text?: string; at?: number; agentId?: string };
const entryOf = (e: Entry) => ({ id: e.id, type: e.type, text: typeof e.text === 'string' ? e.text : '', at: e.at ?? null, ...(e.agentId ? { agentId: e.agentId } : {}) });

const call = (app: App, m: string, p: unknown) => app.engine.call(m as never, p as never) as unknown as Promise<unknown>;

/** One question from a frame, answered or refused (thrown `Refused` with words a screen may show). */
export async function answer(ctx: FrameCtx, op: string, args: unknown): Promise<unknown> {
  const { app, addon, part } = ctx;
  // §1.6: a guest's device shows no add-on screens; should one be open, it gets nothing.
  if (app.guest) throw new Refused('Add-ons are not shown to guests.');
  if (!addon.enabled) throw new Refused('This add-on is switched off.');
  if (!part.active) throw new Refused(part.why || 'This part is not active.');
  if (!(OPS as readonly string[]).includes(op)) throw new Refused(`No such request: ${String(op).slice(0, 40)}.`);
  if (tooBig(args)) throw new Refused('That request is too big.');
  const inScope = (id: string) => !addon.project || app.shells.get(id)?.projectId === addon.project;
  const g = addon.granted ?? {};
  const a = (args ?? {}) as Record<string, unknown>;
  switch (op as Op) {
    case 'thread.current': {
      if (!canRead(g)) throw new Refused('This add-on may not read threads.');
      const id = ctx.threadId ?? app.detail?.id ?? null;
      return id && inScope(id) ? shellOf(app, id) : null;
    }
    case 'threads.list': {
      if (!canRead(g)) throw new Refused('This add-on may not read threads.');
      const limit = Math.max(1, Math.min(200, Number(a.limit) || 50));
      return [...app.shells.values()]
        .filter((s) => !app.isBot(s.agentId) && !s.sideOf && inScope(s.id))
        .sort((x, y) => (y.updatedAt ?? 0) - (x.updatedAt ?? 0))
        .slice(0, limit)
        .map((s) => shellOf(app, s.id));
    }
    case 'thread.read': {
      if (!canRead(g)) throw new Refused('This add-on may not read threads.');
      const id = String(a.id ?? '');
      if (!app.shells.has(id) || !inScope(id)) throw new Refused('No such thread.');
      // A thread on screen is read from what the app has; any other is opened and closed again.
      if (app.detail?.id === id) return (app.detail.entries as unknown as Entry[]).map(entryOf);
      const d = (await app.engine.threadOpen({ id } as never)) as unknown as { entries?: Entry[] };
      void app.engine.threadClose({ id } as never).catch(() => {});
      return (d.entries ?? []).map(entryOf);
    }
    case 'thread.open': {
      // Amendment 2 (5): opens that thread in the app, as a row does; nothing is sent, nothing is changed.
      if (!canRead(g)) throw new Refused('This add-on may not read threads.');
      const id = String(a.id ?? '');
      if (!app.shells.has(id) || !inScope(id)) throw new Refused('No such thread.');
      ctx.openThread?.(id);
      return null;
    }
    case 'post': {
      if (g.threads !== 'write') throw new Refused('This add-on may not write in threads.');
      const threadId = String(a.threadId ?? '');
      const text = String(a.text ?? '');
      if (!app.shells.has(threadId) || !inScope(threadId)) throw new Refused('No such thread.');
      if (!text.trim() || text.length > 20000) throw new Refused('A message needs words (at most 20,000 characters).');
      return call(app, 'addon.post', { id: addon.id, threadId, text });
    }
    case 'call': {
      const handler = String(a.handler ?? '');
      if (!/^[A-Za-z_$][\w$]{0,63}$/.test(handler)) throw new Refused('No such handler.');
      // The engine answers `{value}` (ADDONS.md §11); the frame gets the value itself.
      const r = (await call(app, 'addon.call', { id: addon.id, handler, args: a.args ?? null })) as unknown;
      return r && typeof r === 'object' && 'value' in (r as object) ? (r as { value: unknown }).value : r;
    }
    case 'fetch': {
      const url = String(a.url ?? '');
      if (!netAllows(g.net, url)) throw new Refused('This add-on may not reach that address.');
      const method = String(a.method ?? 'GET').toUpperCase();
      if (!['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD'].includes(method)) throw new Refused('No such method.');
      const headers: Record<string, string> = {};
      for (const [k, v] of Object.entries((a.headers ?? {}) as Record<string, unknown>).slice(0, 40)) headers[String(k).slice(0, 100)] = String(v).slice(0, 4000);
      return fetched(await call(app, 'addon.fetch', { id: addon.id, url, method, headers, body: a.body == null ? null : String(a.body) }));
    }
    case 'storage': {
      const sop = String(a.op ?? '');
      if (!['get', 'set', 'delete', 'list'].includes(sop)) throw new Refused('No such storage request.');
      const key = a.key == null ? undefined : String(a.key).slice(0, 200);
      if (sop !== 'list' && !key) throw new Refused('A key is needed.');
      return call(app, 'addon.storage', { id: addon.id, op: sop, ...(key !== undefined ? { key } : {}), ...(sop === 'set' ? { value: a.value ?? null } : {}) });
    }
    case 'notify': {
      if (!g.notify) throw new Refused('This add-on may not show notifications.');
      const title = String(a.title ?? '').slice(0, 80);
      const body = String(a.body ?? '').slice(0, 300);
      if (!title) throw new Refused('A notification needs a title.');
      app.say(`${addon.name}: ${title}${body ? ` · ${body}` : ''}`, undefined, true);
      return null;
    }
  }
}
