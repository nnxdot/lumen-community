// Round 10 (lane r10-thread): what a request in the chat shows, as plain functions (tests/r10thread.test.ts).
import type { RequestPending, RequestTool, Scope } from '../../protocol/types';
import type { App } from '../../state/app.svelte';

/** What it asks for, in the code face: the command, the file, the address, or the tool. */
export const whatOf = (pd: RequestPending, detail?: string) => pd.command ?? pd.path ?? pd.url ?? pd.title ?? detail ?? '';

/** The lines under it, 12.5 px: "in <folder>", and the file or the address where the command is already shown. */
export function wheresOf(pd: RequestPending): { k: 'cwd' | 'path' | 'url'; v: string }[] {
  const out: { k: 'cwd' | 'path' | 'url'; v: string }[] = [];
  if (pd.path && pd.command) out.push({ k: 'path', v: pd.path });
  if (pd.url && (pd.command || pd.path)) out.push({ k: 'url', v: pd.url });
  if (pd.cwd) out.push({ k: 'cwd', v: pd.cwd });
  return out;
}

export const toolIcon = (t: RequestTool) => (t === 'run' ? 'terminal' : t === 'fetch' ? 'globe' : t === 'read' ? 'eye' : t === 'edit' ? 'file-diff' : t === 'write' ? 'file-plus' : t === 'plan' ? 'list-checks' : 'zap');

const ORDER: Scope[] = ['once', 'thread', 'project', 'computer', 'read'];
/** The reaches this request can be allowed for, in their order. */
export const reachesOf = (pd: RequestPending) => ORDER.filter((x) => (pd.scopes ?? ['once']).includes(x) || x === 'once');

/** How far Allow reaches for this request: what was picked (the menu, or 1, 2, 3), else This time. */
export function reachOf(app: App, id: string, pd: RequestPending): Scope {
  const sc = app.scope.get(id);
  return sc && reachesOf(pd).includes(sc) ? sc : 'once';
}
/** Picks how far Allow reaches for this request; it allows nothing. */
export function setReach(app: App, id: string, pd: RequestPending, sc: Scope) {
  app.reachFor.set(id, pd.id);
  app.scope.set(id, sc);
}
/** A reach picked for an earlier request is not this one's (the A key reads app.scope): forgotten when a new one
 *  shows. */
export function freshReach(app: App, id: string, pd: RequestPending) {
  // Which request a thread's reach belongs to is the app's (app.reachFor), so 1, 2, 3 pressed before this request's
  // block mounted count for it.
  if (app.reachFor.get(id) === pd.id) return;
  app.reachFor.set(id, pd.id);
  if (app.scope.has(id)) app.scope.delete(id);
}
