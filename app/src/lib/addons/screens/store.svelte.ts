// Round 19, lane addons-screens (ADDONS.md §4, §8, §1.6): what this device knows of her add-ons. The list comes from
// `addons.list` when the engine says it has add-ons (`addons` in hello's features) and is read again at each `addons`
// event; badges and meters arrive as events. A guest's connection has none (§1.6): nothing is asked and nothing is
// shown. Bundles are asked for once per hash (`addon.files`) and kept for the session. Nothing here runs a timer.
import type { App } from '../../state/app.svelte';
import type { AddonInfo, BadgeEvent, PartInfo, SayEvent, UsageEvent } from './contract';
import { addons, shownHere } from './live.svelte';
import { SvelteSet } from 'svelte/reactivity';

// Explicit one-way consent on this device for this session and this pair of package hashes.
export const sharing = new SvelteSet<string>();
export const channel = (src:AddonInfo, dst:AddonInfo) => JSON.stringify([src.id,src.hash,dst.id,dst.hash,src.project??null]);
export function deliver(app: App, event: SayEvent) {
  for(const fn of sayers) fn(event);
  if (!sharing.size || app.guest) return;
  const src = addons.list.find(a=>a.id===event.addonId);
  if (!src || !shownHere(app,src) || !src.granted?.logic) return;
  for(const dst of addons.list) {
    if (src.id===dst.id || src.project!==dst.project || !shownHere(app,dst) || !sharing.has(channel(src,dst))) continue;
    // Forward to open frames only. Do not re-emit an engine event or invoke another handler.
    for (const fn of sayers) fn({addonId:dst.id,partId:'',data:{from:src.id,part:event.partId,value:event.data}});
  }
}
export { addons, addonOf, deviceOf, forDevice, partsHere, shownHere } from './live.svelte';

/** What a screen hears from its own logic (`addon.say`), for the frames that are open. */
const sayers = new Set<(e: SayEvent) => void>();
export function onSay(fn: (e: SayEvent) => void) {
  sayers.add(fn);
  return () => void sayers.delete(fn);
}

let started: App | null = null;
let stop: (() => void) | null = null;
/** At start (Host.svelte): follows the engine's add-ons on this connection. Returns the stop. */
export function startAddons(app: App): () => void {
  if (started === app && stop) return stop;
  started = app;
  // For the checkers (checks/r19screens.mjs): what this device knows, read only.
  (globalThis as { __lumenAddons?: unknown }).__lumenAddons = addons;
  const read = async () => {
    if (app.guest || !app.has('addons')) {
      addons.list = [];
      addons.v++;
      return;
    }
    try {
      const r = (await app.engine.call('addons.list' as never, {} as never)) as unknown as { addons?: AddonInfo[] };
      addons.list = Array.isArray(r?.addons) ? r.addons : [];
    } catch {
      addons.list = [];
    }
    addons.v++;
  };
  const offE = app.engine.listen((f) => {
    const ev = f.event as string;
    const d = f.data as unknown;
    if (ev === 'addons') void read();
    else if (ev === 'addon.badge') {
      const b = d as BadgeEvent;
      const k = `${b.addonId}|${b.threadId}`;
      if (!b.text) delete addons.badges[k];
      else addons.badges[k] = { text: String(b.text).slice(0, 24), tone: b.tone ?? 'info', addonId: b.addonId };
    } else if (ev === 'addon.usage') {
      const u = d as UsageEvent;
      addons.usage[`${u.addonId}/${u.partId}`] = u;
    } else if (ev === 'addon.say') deliver(app,d as SayEvent);
  });
  const offS = app.engine.onStatus((s) => { if (s === 'open') void read(); else sharing.clear(); });
  if (app.status === 'open') void read();
  stop = () => {
    sharing.clear();
    offE();
    offS();
    started = null;
    stop = null;
  };
  return stop;
}

/** A bundle's files by hash (§4 `addon.files`): asked once for each hash, kept for the session. */
const bundles = new Map<string, Promise<Record<string, string>>>();
export function filesOf(app: App, a: AddonInfo): Promise<Record<string, string>> {
  const k = `${a.id}@${a.hash}`;
  let p = bundles.get(k);
  if (!p) {
    p = (app.engine.call('addon.files' as never, { id: a.id, hash: a.hash } as never) as unknown as Promise<{ files?: Record<string, string> }>).then((r) => r?.files ?? {});
    p.catch(() => bundles.delete(k));
    bundles.set(k, p);
  }
  return p;
}

/** A part's fields from its manifest (`addon.json` in the bundle), where the list didn't carry them. */
export async function partFields(app: App, a: AddonInfo, partId: string): Promise<PartInfo | null> {
  const p = a.parts.find((x) => x.id === partId) ?? null;
  if (!p) return null;
  if (p.kind === 'pane' || p.kind === 'card' ? p.entry : p.kind === 'command' ? p.template || p.handler : p.kind === 'template' ? p.text : true) return p;
  try {
    const files = await filesOf(app, a);
    const m = JSON.parse(decode(files['addon.json'] ?? '')) as { parts?: PartInfo[] };
    const q = m.parts?.find((x) => x.id === partId);
    return q ? { ...q, ...p, entry: p.entry ?? q.entry, template: p.template ?? q.template, handler: p.handler ?? q.handler, text: p.text ?? q.text, description: p.description ?? q.description, height: p.height ?? q.height, scope: p.scope ?? q.scope, title: p.title ?? q.title } : p;
  } catch {
    return p;
  }
}

/** Base64 to text (UTF-8). */
export function decode(b64: string): string {
  const s = atob(b64);
  const u = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) u[i] = s.charCodeAt(i);
  return new TextDecoder().decode(u);
}
