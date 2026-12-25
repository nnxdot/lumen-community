// Round 9, lane inbox: what Archive, Tags, Folder and the keys for several threads do (SHELL-01, 05, 07, 08), as the
// current Lumen does them (its ThreadMenu.kt and InboxActions). Loaded with the menu and the bar that use it, never in
// the first script. Every change is the engine's (`thread.update`, `folder.rename`); the shell event that follows
// redraws the lists.
import type { App } from '../state/app.svelte';
import { clearPicks } from '../state/pick.svelte';
import { snoozeTime } from '../time';
import { WF } from '../words-filing';

/** A tag as kept (the engine's own rule, filing.rs). */
export const tagOf = (t: string) => t.trim().replace(/^#+|#+$/g, '').trim().toLowerCase().split(/\s+/).filter(Boolean).join('-');

const busy = (app: App, id: string) => {
  const s = app.shells.get(id);
  return !s || s.run === 'working' || s.run === 'waiting';
};
export const canArchive = (app: App, id: string) => !busy(app, id);

async function each(app: App, ids: string[], p: (id: string) => Record<string, unknown>) {
  try {
    await Promise.all(ids.map((id) => app.engine.threadUpdate({ id, ...p(id) })));
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}

/** The selection moves on from what left the list, to the row after the first of them (the current Lumen's way). */
function moveOn(app: App, ids: string[]) {
  if (app.phone) {
    if (app.pstack.some((x) => ids.includes(x.id))) while (app.pstack.length) app.popPage();
    return;
  }
  const o = app.listOrder();
  const k = Math.min(...ids.map((id) => o.indexOf(id)).filter((i) => i >= 0));
  const rest = o.filter((id) => !ids.includes(id));
  if (Number.isFinite(k) && (!app.sel || ids.includes(app.sel))) app.moveOn(rest[Math.min(k, rest.length - 1)] ?? null);
}

export async function archive(app: App, ids: string[]) {
  ids = ids.filter((id) => canArchive(app, id));
  if (!ids.length) return void app.warn(WF.archiveBusy);
  moveOn(app, ids);
  clearPicks();
  if (!(await each(app, ids, () => ({ archived: true })))) return;
  app.say(ids.length === 1 ? WF.archivedOne : WF.archivedN(ids.length), () => {
    void each(app, ids, () => ({ archived: false }));
    app.toast = null;
  });
}

export async function unarchive(app: App, id: string) {
  if (await each(app, [id], () => ({ archived: false }))) app.say(WF.unarchivedOne);
}

export async function doneAll(app: App, ids: string[]) {
  ids = ids.filter((id) => !app.shells.get(id)?.done);
  if (!ids.length) return;
  moveOn(app, ids);
  clearPicks();
  if (!(await each(app, ids, () => ({ done: true })))) return;
  app.say(WF.doneN(ids.length), () => {
    void each(app, ids, () => ({ done: false }));
    app.toast = null;
  });
}

export async function snoozeAll(app: App, ids: string[]) {
  if (!ids.length) return;
  const { at, words } = snoozeTime(Date.now());
  moveOn(app, ids);
  clearPicks();
  if (!(await each(app, ids, () => ({ snoozedUntil: at })))) return;
  app.say(WF.snoozedN(ids.length, words), () => {
    void each(app, ids, () => ({ snoozedUntil: 0 }));
    app.toast = null;
  });
}

/** Every tag in use, the most used first, then by name (the current Lumen's `allTags`). */
export function allTags(app: App): string[] {
  const n = new Map<string, number>();
  for (const s of app.shells.values()) for (const t of s.tags ?? []) n.set(t, (n.get(t) ?? 0) + 1);
  return [...n].sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1)).map((x) => x[0]);
}

export async function toggleTag(app: App, id: string, tag: string) {
  const s = app.shells.get(id);
  const t = tagOf(tag);
  if (!s || !t) return;
  const had = (s.tags ?? []).includes(t);
  const tags = had ? (s.tags ?? []).filter((x) => x !== t) : [...(s.tags ?? []), t];
  if (await each(app, [id], () => ({ tags }))) app.say(had ? WF.untagged(t) : WF.tagged(t));
}

/** A project's folders, by name as people read them ("Spike 2" before "Spike 10"). */
export function foldersOf(app: App, projectId: string | undefined): string[] {
  if (!projectId) return [];
  const names = new Set<string>();
  for (const s of app.shells.values()) if (s.projectId === projectId && s.folder && !s.archived) names.add(s.folder);
  return [...names].sort((a, b) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' }));
}

export async function setFolder(app: App, id: string, folder: string) {
  const f = folder.trim();
  if (await each(app, [id], () => ({ folder: f }))) app.say(f ? WF.inFolder(f) : WF.outOfIt);
}

export async function renameFolder(app: App, projectId: string, name: string, to: string) {
  try {
    await app.engine.call('folder.rename', { projectId, name, to: to.trim() });
  } catch (e) {
    app.fail(e);
  }
}
