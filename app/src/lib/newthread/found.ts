// The threads a search finds (round 9): one row each. What the engine found comes first, in its order (titles, then
// what was said by rank), a thread's line being where its words were said when the engine found them there; then the
// titles that hold every word, from what the app holds (before the engine answers, and for one letter). Filters narrow
// both; with filters and no words, every thread that passes them, newest first. A bot's chat is never listed.
import type { App } from '../state/app.svelte';
import type { SearchHit } from '../protocol/types';
import { matchesAll, type Query } from './filters';
import { worldOf } from './world';

export type Found = { id: string; hit?: SearchHit };
/** Rows a search lists, at most. */
export const FOUND_MAX = 30;

export function found(app: App, q: Query, hits: SearchHit[]): Found[] {
  const w = worldOf(app);
  const ok = (id: string) => {
    const s = app.shells.get(id);
    return !!s && !app.isBot(s.agentId) && matchesAll(q.filters, s, w);
  };
  const out: Found[] = [];
  const at = new Map<string, number>();
  for (const h of hits) {
    if (!ok(h.threadId)) continue;
    const i = at.get(h.threadId);
    if (i === undefined) {
      at.set(h.threadId, out.length);
      out.push({ id: h.threadId, hit: h });
    } else if (!out[i].hit?.entryId && h.entryId) out[i] = { id: h.threadId, hit: h };
  }
  const words = q.words.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length && !q.filters.length) return out;
  for (const id of app.all) {
    if (out.length >= FOUND_MAX) break;
    if (at.has(id) || !ok(id)) continue;
    const t = (app.shells.get(id)?.title ?? '').toLowerCase();
    if (words.every((x) => t.includes(x))) {
      at.set(id, out.length);
      out.push({ id });
    }
  }
  return out.slice(0, FOUND_MAX);
}
