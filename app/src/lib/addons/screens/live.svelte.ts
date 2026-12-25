// Round 19, lane addons-screens: the little of add-ons a list row needs (in the first script, so it stays small): what
// this device knows of her add-ons, and which parts show here. Filled by store.svelte.ts (loaded after the first
// screen); read by the rows' badges, the usage marks and every add-on screen.
import type { App } from '../../state/app.svelte';
import type { AddonInfo, Device, PartInfo, PartKind, UsageEvent } from './contract';

export const addons = $state({
  list: [] as AddonInfo[],
  /** `${addonId}|${threadId}` → the badge its logic last gave (§3.1 badge). */
  badges: {} as Record<string, { text: string; tone: string; addonId: string }>,
  /** `${addonId}/${partId}` → a meter's last figures. */
  usage: {} as Record<string, UsageEvent>,
  /** Bumped at each list read, so a frame that shows a part re-checks it. */
  v: 0,
});

/** The device this app is, in the contract's words (§3.1 `on`). */
export const deviceOf = (app: App): Device => (app.layout === 'computer' ? 'computer' : app.layout === 'fold' ? 'fold' : 'phone');

/** This device's id as the engine knows it, where the app has one (the engine's own per-device switch, §4 devices). */
const myId = (app: App) => (app as unknown as { deviceId?: string }).deviceId ?? null;

/** Whether the add-on shows on this device at all: never for a guest (§1.6), only switched on, and not switched off
 *  here. */
export function shownHere(app: App, a: AddonInfo): boolean {
  if (app.guest) return false;
  if (!a.enabled) return false;
  if (a.project && a.project !== (app.newThread?.projectId ?? (app.sel ? app.shells.get(app.sel)?.projectId : undefined))) return false;
  const id = myId(app);
  return !(id && a.devices?.[id]?.on === false);
}

const names = (on: PartInfo['on'] | undefined) => (on?.length ? on : ['all']);
/** Whether a part names this device. */
export const forDevice = (p: PartInfo, d: Device) => names(p.on).some((x) => x === 'all' || x === d);

/** Every active part of `kind` that shows on this device, each with its add-on. */
export function partsHere(app: App, kind: PartKind): { a: AddonInfo; p: PartInfo }[] {
  void addons.v;
  if (app.guest) return [];
  const d = deviceOf(app);
  const out: { a: AddonInfo; p: PartInfo }[] = [];
  for (const a of addons.list) {
    if (!shownHere(app, a)) continue;
    for (const p of a.parts) if (p.kind === kind && p.active && forDevice(p, d)) out.push({ a, p });
  }
  return out;
}

export const addonOf = (id: string) => addons.list.find((a) => a.id === id) ?? null;

