// Round 19, lane addons-manage: what Settings → Add-ons, an add-on's page and the install card share for one engine:
// the list (`addons.list`, read again at each `addons` event), the examples, and every call they make (ADDONS.md §4).
// It listens to the engine only while something on screen uses it. Nothing here ever answers a request, changes an
// access level or reads a secret back (ADDONS.md §1.4, §1.5): there is no call for it.
import type { App } from '../state/app.svelte';
import type { AddonExample, AddonInfo, AddonsList, Permissions, PermissionKey } from './standin';


/** The engine's methods this lane calls, by name. Typed here until lane core adds them to `Methods`; at merge the
 *  casts can go. */
type Call = (method: string, params: unknown) => Promise<unknown>;

/** Every method this file may call. A test (`addons-manage.test.ts`) holds it to this list. */
export const CALLS = ['addons.list', 'addons.examples', 'addon.check', 'addon.install', 'addon.manage', 'addon.example', 'addon.allow', 'addon.enable', 'addon.revoke', 'addon.remove', 'addon.export', 'addon.secret', 'pending.answer'] as const;
export type CallName = (typeof CALLS)[number];

export class AddonsStore {
  list = $state.raw<AddonInfo[]>([]);
  examples = $state.raw<AddonInfo[]>([]);
  /** This device's id, as the engine names the caller. */
  device = $state<string | null>(null);
  read = $state(false);
  failed = $state(false);
  private off: (() => void) | null = null;
  private users = 0;
  constructor(private app: App) {}

  private call<T>(method: CallName, params: unknown): Promise<T> {
    return (this.app.engine.call as unknown as Call)(method, params) as Promise<T>;
  }

  /** Listens to `addons` events while a part of it is on screen. */
  hold(): () => void {
    if (this.users++ === 0) {
      this.off = this.app.engine.listen((f) => {
        if ((f.event as string) === 'addons') void this.look();
      });
      void this.look();
    }
    return () => {
      if (--this.users === 0) {
        this.off?.();
        this.off = null;
      }
    };
  }

  async look() {
    try {
      const r = await this.call<AddonsList>('addons.list', {});
      this.list = r.addons;
      this.device = r.device ?? null;
      this.failed = false;
    } catch {
      this.failed = !this.list.length;
    } finally {
      this.read = true;
    }
    try {
      const e = await this.call<{ examples: AddonExample[] }>('addons.examples', {});
      this.examples = e.examples.map((x) => ({ ...x, origin: 'mine', granted: {}, asked: x.asked ?? {}, parts: x.parts ?? [], devices: x.devices ?? {}, enabled: x.enabled ?? true, hash: x.hash ?? '', installedAt: 0, updatedAt: 0 }) as AddonInfo);
    } catch {
      this.examples = [];
    }
  }

  get(id: string) {
    return this.list.find((a) => a.id === id);
  }
  private put(a: AddonInfo) {
    this.list = this.list.some((x) => x.id === a.id) ? this.list.map((x) => (x.id === a.id ? a : x)) : [...this.list, a];
    return a;
  }

  /** On for this device: on as a whole, and not turned off here. */
  onHere(a: AddonInfo) {
    return a.enabled && (this.device ? a.devices?.[this.device]?.on !== false : true);
  }

  check(manifest: unknown, files: Record<string, string>) {
    return this.call<{ ok: boolean; problems: { field: string; problem: string }[] }>('addon.check', { manifest, files });
  }
  async manage(a: AddonInfo, change:{project:string}|{restore:string}) {
    return this.put((await this.call<{addon:AddonInfo}>('addon.manage',{id:a.id,current:a.hash,...change})).addon);
  }
  async install(file: unknown) {
    return this.put((await this.call<{ addon: AddonInfo }>('addon.install', { file })).addon);
  }
  /** An example (ADDONS.md Amendment 2.1): `addon.example` installs it as hers with nothing granted and nothing
   *  running; then `addon.allow` grants what she left ticked on its install card. */
  async installExample(id: string, version: string, grant: Permissions) {
    await this.call('addon.example', { id });
    return this.put((await this.call<{ addon: AddonInfo }>('addon.allow', { id, version, grant })).addon);
  }
  /** Installed already: an example is shown as Added. */
  has(id: string) {
    return this.list.some((a) => a.id === id);
  }
  /** Grants exactly `grant` for that version: from the install card, a held update, or one Grant on its page. */
  async allow(id: string, version: string, grant: Permissions) {
    return this.put((await this.call<{ addon: AddonInfo }>('addon.allow', { id, version, grant })).addon);
  }
  async enable(id: string, enabled: boolean, device?: string) {
    await this.call('addon.enable', { id, enabled, ...(device ? { device } : {}) });
    await this.look();
  }
  async revoke(id: string, permission: PermissionKey) {
    await this.call('addon.revoke', { id, permission });
    await this.look();
  }
  /** `keepLooks` (Amendment 2.3): keep the themes its looks put in the theme store, or remove them too. */
  async remove(id: string, keepLooks = true) {
    await this.call('addon.remove', { id, keepLooks });
    this.list = this.list.filter((a) => a.id !== id);
  }
  exportFile(id: string) {
    return this.call<{ file: unknown }>('addon.export', { id });
  }
  /** Sets a secret. There is no way to read one back. */
  async secret(id: string, name: string, value: string) {
    await this.call('addon.secret', { id, name, value });
  }
  /** The install card's Not now: the card's own pending is put away; nothing is installed. */
  notNow(pendingId: string) {
    return this.call('pending.answer', { id: pendingId, decision: 'deny' });
  }
}

const stores = new WeakMap<App, AddonsStore>();
export function addonsOf(app: App): AddonsStore {
  let s = stores.get(app);
  if (!s) stores.set(app, (s = new AddonsStore(app)));
  return s;
}

/** What one permission key grants out of what was asked: Grant on a page adds just this one to what is granted. */
export function withOne(granted: Permissions, asked: Permissions, key: PermissionKey): Permissions {
  return { ...granted, [key]: asked[key] } as Permissions;
}

/** A tick on an install card (Amendment 2.2): a whole permission (`threads`, `commands`, `notify`, `events`), or one
 *  host (`net:<host>`), one project path (`files:<i>`, its place in what was asked) or one secret (`secrets:<name>`). */
export type Tick = string;

/** Every tick an install card starts with: all of what was asked, each host, path and secret on its own. */
export function allTicks(asked: Permissions): Set<Tick> {
  const t = new Set<Tick>();
  if (asked.threads) t.add('threads');
  if (asked.commands) t.add('commands');
  if (asked.notify) t.add('notify');
  if (asked.events?.length) t.add('events');
  // Core's `logic` permission (ADDONS.md §11): ticked like any other, so its code runs once she allows it.
  if (asked.logic) t.add('logic');
  for (const h of asked.net ?? []) t.add(`net:${h}`);
  for (const s of asked.secrets ?? []) t.add(`secrets:${s}`);
  (asked.files ?? []).forEach((_, i) => t.add(`files:${i}`));
  return t;
}

/** What she left ticked, as a grant: never more than was asked. */
export function ticked(asked: Permissions, keep: Set<Tick>): Permissions {
  const out: Permissions = {};
  if (asked.threads && keep.has('threads')) out.threads = asked.threads;
  if (asked.commands && keep.has('commands')) out.commands = true;
  if (asked.notify && keep.has('notify')) out.notify = true;
  if (asked.events?.length && keep.has('events')) out.events = [...asked.events];
  if (asked.logic && keep.has('logic')) out.logic = true;
  const net = (asked.net ?? []).filter((h) => keep.has(`net:${h}`));
  if (net.length) out.net = net;
  const secrets = (asked.secrets ?? []).filter((s) => keep.has(`secrets:${s}`));
  if (secrets.length) out.secrets = secrets;
  const files = (asked.files ?? []).filter((_, i) => keep.has(`files:${i}`));
  if (files.length) out.files = files;
  return out;
}

/** How many permissions a grant gives, for Allow's words. */
export const grantCount = (g: Permissions) => Object.values(g).filter((v) => v !== undefined && v !== false && !(Array.isArray(v) && !v.length)).length;
