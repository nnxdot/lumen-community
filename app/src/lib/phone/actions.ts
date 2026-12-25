// What only a phone and a Fold do with the app's state, kept out of a computer's first script: up and down through
// Needs you on a page, Next from an answered page, and the inbox's More sheet.
import type { App } from '../state/app.svelte';
import { bucketOf } from '../state/buckets';
import { W } from '../words';
import { WP } from '../words-phone';

/** Up and down on a phone's page: the item before or after this one in Needs you, in place of it. */
export function stepPage(app: App, d: number) {
  const top = app.pstack.at(-1);
  if (!top) return;
  const ids = app.need.filter((x) => x === top.id || bucketOf(app.shells.get(x)!) === 'need');
  const k = ids.indexOf(top.id);
  const next = k < 0 ? undefined : ids[k + d];
  if (!next) return;
  if (app.held && app.held !== next) app.release();
  app.pstack = [...app.pstack.slice(0, -1), { id: next, view: 'item' }];
  app.sel = next;
  app.view = 'item';
  void app.showSelected();
}
/** The next request or question, from an answered page: in place of it on a phone, selected on a Fold. */
export function goNext(app: App, id: string) {
  if (!app.phone) return app.select(id);
  app.release();
  app.pstack = [...app.pstack.slice(0, -1), { id, view: 'item' }];
  app.sel = id;
  app.view = 'item';
  void app.showSelected();
}
export async function markAllRead(app: App) {
  const ids = [...app.need, ...app.changed].filter((id) => app.shells.get(id)?.unread);
  const ok = await Promise.all(ids.map((id) => app.engine.threadUpdate({ id, unread: false }).then(() => true, () => false)));
  app.say(ok.every(Boolean) ? WP.allRead : W.failedAction);
}
export async function markAllDone(app: App) {
  const ids = [...app.need, ...app.changed];
  const ok = await Promise.all(ids.map((id) => app.engine.threadUpdate({ id, done: true }).then(() => true, () => false)));
  app.say(ok.every(Boolean) ? WP.allDone : W.failedAction);
}
