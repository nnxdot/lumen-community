// Round 19 (addons-phone): which add-on parts a phone or a Fold offers (ADDONS.md §1.6, §1.7, §3.1). Pure, for tests.
import type { AddonDevice, AddonInfo, AddonPartInfo } from './types';

/** A part is drawn here when its `on` names this kind of device (absent: all). */
export const onHere = (p: AddonPartInfo, d: AddonDevice) => !p.on?.length || p.on.includes('all') || p.on.includes(d);

/** An add-on is on for this device: enabled, and not turned off for this device by id. */
export const enabledHere = (a: AddonInfo, deviceId?: string | null) => a.enabled && !(deviceId && a.devices?.[deviceId]?.on === false);

export interface Offered {
  addon: AddonInfo;
  part: AddonPartInfo;
}

/**
 * The parts of one kind this device offers: only active ones (an imported add-on's logic parts and any part whose
 * permission isn't granted are inactive, §1.7, §3.2), on add-ons enabled here, drawn for this device. A guest's
 * device offers none (§1.6), whatever the list says.
 */
export function offered(list: readonly AddonInfo[], kind: string, d: AddonDevice, opts: { guest: boolean; deviceId?: string | null }): Offered[] {
  if (opts.guest) return [];
  const out: Offered[] = [];
  for (const a of list) {
    if (!enabledHere(a, opts.deviceId)) continue;
    for (const p of a.parts) if (p.kind === kind && p.active && onHere(p, d)) out.push({ addon: a, part: p });
  }
  return out;
}

/** `share` parts exist on a phone and a Fold only (§3.1). */
export const shareParts = (list: readonly AddonInfo[], d: AddonDevice, opts: { guest: boolean; deviceId?: string | null }) =>
  d === 'computer' ? [] : offered(list, 'share', d, opts);

/**
 * A share part's prompt with what was shared in it: `{{shared}}`, `{{date}}`, `{{thread.title}}`, `{{project.name}}`,
 * in one pass, so words in what was shared are never read as fields themselves. Unknown fields stay as written.
 */
export function fill(prompt: string, f: { shared: string; date: string; threadTitle?: string; projectName?: string }): string {
  return prompt.replace(/\{\{\s*(shared|date|thread\.title|project\.name)\s*\}\}/g, (_m, k: string) =>
    k === 'shared' ? f.shared : k === 'date' ? f.date : k === 'thread.title' ? (f.threadTitle ?? '') : (f.projectName ?? ''),
  );
}

/** What a share carries, at most (the shell cuts it already, share.rs). */
export const SHARE_MOST = 64 * 1024;

/** What was shared, as one piece of text: the subject on a line above the text when both are there and differ. */
export function sharedText(text: string, subject: string): string {
  const t = text.trim();
  const s = subject.trim();
  const both = s && t && !t.startsWith(s) ? `${s}\n${t}` : t || s;
  return both.slice(0, SHARE_MOST);
}
