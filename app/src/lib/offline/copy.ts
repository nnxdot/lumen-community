// REMOTE.md "The offline copy" (round 9, CONNECT-06): what a device keeps of a computer's last state, and its bounds.
// The lists whole; of the 20 threads opened most recently, each one's last 100 entries (a command's output cut to its
// last 20 lines), what waits in it and its queue; at most 4 MB, the threads opened longest ago going first. A copy whose
// computer was last heard from more than 30 days ago is not read.
import type * as P from '../protocol/types';

export interface KeptThread {
  id: string;
  /** When it was last kept. */
  at: number;
  d: P.ThreadDetail;
}
export interface Copy {
  v: 1;
  /** When it was written. */
  at: number;
  /** When the computer was last heard from. */
  heard: number;
  machineName: string;
  snap: P.Snapshot;
  /** Newest first. */
  threads: KeptThread[];
}
export const COPY_MOST = 4 * 1024 * 1024;
export const THREADS_MOST = 20;
export const ENTRIES_MOST = 100;
export const OUTPUT_LINES = 20;
export const COPY_DAYS = 30;
const DAY = 24 * 3600 * 1000;

/** A thread's detail as it is kept: its last entries, outputs cut, a working step shown as it was. */
export function trimDetail(d: P.ThreadDetail, most = ENTRIES_MOST): P.ThreadDetail {
  const cut = d.entries.length > most;
  const entries = (cut ? d.entries.slice(-most) : d.entries).map((e) => {
    if (e.type !== 'agent' || !e.steps.some((s) => (s.output?.length ?? 0) > OUTPUT_LINES)) return e;
    return { ...e, steps: e.steps.map((s) => (s.output && s.output.length > OUTPUT_LINES ? { ...s, output: s.output.slice(-OUTPUT_LINES) } : s)) };
  });
  const out: P.ThreadDetail = { shell: d.shell, entries, pending: d.pending, queue: d.queue };
  if (cut || d.more) out.more = true;
  if (d.draft) out.draft = d.draft;
  return out;
}

const encoder = new TextEncoder();
const bytes = (s: string) => encoder.encode(s).length;

/** Encode each candidate once. Stop at the first thread that would exceed the UTF-8 budget.
 * Snapshot values can be live proxies: all serialization finishes before the asynchronous write. */
export function encodeCopy(c: Copy): string {
  const { threads, ...meta } = c;
  let text = JSON.stringify({ ...meta, threads: [] });
  const base = bytes(text);
  if (base <= COPY_MOST) {
    const parts: string[] = [];
    let free = COPY_MOST - base;
    for (const t of threads.slice(0, THREADS_MOST)) {
      const part = JSON.stringify(t);
      free -= bytes(part) + (parts.length ? 1 : 0);
      if (free < 0) break;
      parts.push(part);
    }
    // The last field above is always the empty threads array.
    return text.slice(0, -2) + parts.join(',') + ']}';
  }
  // The lists alone are over it: a computer with tens of thousands of threads keeps the newest it can.
  let shells = c.snap.threads;
  while (bytes(text) > COPY_MOST && shells.length > 1) {
    shells = [...shells].sort((a, b) => b.updatedAt - a.updatedAt).slice(0, Math.floor(shells.length / 2));
    text = JSON.stringify({ ...c, snap: { ...c.snap, threads: shells }, threads: [] });
  }
  return text;
}

/** The copy from its text, or null: none, not a copy, or its computer last heard from more than 30 days ago. */
export function decodeCopy(text: string | null, now: number): Copy | null {
  if (!text) return null;
  let c: Copy;
  try {
    c = JSON.parse(text) as Copy;
  } catch {
    return null;
  }
  if (!c || c.v !== 1 || typeof c.at !== 'number' || typeof c.heard !== 'number' || !c.snap || !Array.isArray(c.snap.threads) || !Array.isArray(c.threads)) return null;
  if (!c.snap.engine || !Array.isArray(c.snap.machines) || !Array.isArray(c.snap.projects) || !Array.isArray(c.snap.agents)) return null;
  if (now - c.heard > COPY_DAYS * DAY) return null;
  c.threads = c.threads.filter((t) => t && typeof t.id === 'string' && t.d && Array.isArray(t.d.entries));
  return c;
}

// Kept threads are detached snapshots. Cache only their byte counts, without retaining a second JSON copy.
const costs = new WeakMap<KeptThread, number>();

/** Cut to the offline window before walking reactive data. Bound the in-memory history as well as the file. */
export function keepThread(list: KeptThread[], id: string, d: P.ThreadDetail, at: number): KeptThread[] {
  let most = ENTRIES_MOST;
  let json = JSON.stringify({ id, at, d: trimDetail(d, most) });
  let size = bytes(json);
  while (size > COPY_MOST && most > 1) {
    most = Math.max(1, Math.floor(Math.min(most, d.entries.length) / 2));
    json = JSON.stringify({ id, at, d: trimDetail(d, most) });
    size = bytes(json);
  }
  if (size > COPY_MOST) return list.filter(t => t.id !== id);
  const newest: KeptThread = JSON.parse(json);
  costs.set(newest, size);
  const kept = [newest];
  for (const t of list) {
    if (t.id === id) continue;
    if (kept.length >= THREADS_MOST) break;
    const n = costs.get(t) ?? bytes(JSON.stringify(t));
    costs.set(t, n);
    if (size + n > COPY_MOST) break;
    size += n;
    kept.push(t);
  }
  return kept;
}

/** Search in the copy (REMOTE.md "Search across her computers"): titles first, then the words of the entries kept,
 *  each group newest first. */
export function searchCopy(c: { snap: P.Snapshot; threads: KeptThread[] }, query: string, limit = 20): P.SearchHit[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const has = (t: string) => {
    const x = t.toLowerCase();
    return words.every((w) => x.includes(w));
  };
  const titles: P.SearchHit[] = c.snap.threads
    .filter((s) => has(s.title))
    .sort((a, b) => b.updatedAt - a.updatedAt)
    .map((s) => ({ threadId: s.id, title: s.title, snippet: s.title, at: s.updatedAt }));
  const said: P.SearchHit[] = [];
  for (const t of c.threads)
    for (const e of t.d.entries) {
      const text = e.type === 'user' || e.type === 'agent' ? e.text : '';
      if (!text || !has(text)) continue;
      const i = text.toLowerCase().indexOf(words[0]);
      const snippet = text.slice(Math.max(0, i - 40), i + 80).replace(/\s+/g, ' ').trim();
      said.push({ threadId: t.id, entryId: e.id, title: t.d.shell.title, snippet, at: e.at, saidBy: e.type === 'user' ? 'user' : 'agent', ...(e.type === 'agent' ? { agentId: e.agentId } : {}) });
    }
  said.sort((a, b) => b.at - a.at);
  return [...titles, ...said].slice(0, limit);
}
