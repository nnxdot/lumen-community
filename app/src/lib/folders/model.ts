// Round 28 (lane folders, Sam's 105; drawing r28-notes/22-folders.html, her picks): her folders in the Inbox and
// Threads, as rows of the list. Pure: what the app knows comes in as functions, so the tests need no app.
// - A folder is a row: closed, its threads aren't drawn; open, they follow it, behind a thin line.
// - It sits anywhere in the list, where she put it (her order of the place, `listOrders`, holds `folder_<id>`): before
//   the first row she placed after it, else after the last row she placed before it; never placed, at the top. Not
//   pinned to the top, not sorted by state, and whatever the grouping: it goes into the group of the row it sits by.
// - A thread in a folder the list shows is drawn in the folder only, not in its group; the groups' counts leave it out.
import type { ThreadFolder } from '../protocol/types-folders';
import { entryFolder, folderEntry } from './rules';

/** A folder's row. `n`: its threads this list shows. */
export type FolderItem = { t: 'fd'; id: string; fid: string; open: boolean; n: number };
/** A thread's row inside a folder. */
export type InRow = { t: 'row'; id: string; f: string };

export const folderItemId = (fid: string) => 'fd:' + fid;
/** The folder a list item is the row of, or null. */
export const fdOf = (x: { t: string; id: string }) => (x.t === 'fd' ? x.id.slice(3) : null);
/** The folder a row is drawn in, or null. */
export const inOf = (x: { t: string; f?: string }) => (x.t === 'row' && typeof x.f === 'string' ? x.f : null);

export interface FolderIn {
  folders: readonly ThreadFolder[];
  /** A thread this place shows (in any group, folded or not). */
  shows: (id: string) => boolean;
  /** Her order of the place, with the folders' entries. */
  order: readonly string[] | undefined;
  open: (fid: string) => boolean;
  /** A filter is on: a folder with none of its threads in the list is left out. */
  hideEmpty: boolean;
}

/** The threads of the folders a list shows, drawn in their folder rather than in their group. */
export function inFolders(i: Pick<FolderIn, 'folders' | 'shows'>): Set<string> {
  const out = new Set<string>();
  for (const f of i.folders) for (const t of f.threads) if (i.shows(t)) out.add(t);
  return out;
}

/** The list with her folders put in, each where she placed it, an open one's threads after it. `items` are the list's
 *  own, without the folders' threads (inFolders). */
export function withFolders<T extends { t: string; id: string }>(items: readonly T[], i: FolderIn): (T | FolderItem | InRow)[] {
  if (!i.folders.length) return [...items];
  const rank = new Map((i.order ?? []).map((id, n) => [id, n]));
  // For each place in the list (before item k; items.length is the end), the folders that go there.
  const at = new Map<number, { f: ThreadFolder; r: number; n: number }[]>();
  const top = items[0]?.t === 'clear' ? 1 : 0;
  i.folders.forEach((f, n) => {
    const kids = f.threads.filter(i.shows);
    if (!kids.length && i.hideEmpty) return;
    const r = rank.get(folderEntry(f.id));
    let k = top;
    // Placed, and something of the list ranks before it: among the rows by her order. Nothing before it: the top, as a
    // folder never placed (a group's head never comes above it).
    if (r !== undefined && items.some((x) => x.t === 'row' && (rank.get(x.id) ?? Infinity) < r)) {
      const after = items.findIndex((x) => x.t === 'row' && (rank.get(x.id) ?? -1) > r);
      if (after >= 0) k = after;
      else {
        let last = -1;
        items.forEach((x, j) => {
          if (x.t === 'row' && (rank.get(x.id) ?? Infinity) < r) last = j;
        });
        if (last >= 0) k = last + 1;
      }
    }
    const l = at.get(k) ?? [];
    l.push({ f, r: r ?? -1, n });
    at.set(k, l);
  });
  const out: (T | FolderItem | InRow)[] = [];
  const put = (k: number) => {
    const l = at.get(k);
    if (!l) return;
    l.sort((a, b) => a.r - b.r || a.n - b.n);
    for (const { f } of l) {
      const kids = f.threads.filter(i.shows);
      const open = i.open(f.id);
      out.push({ t: 'fd', id: folderItemId(f.id), fid: f.id, open, n: kids.length });
      if (open) for (const id of kids) out.push({ t: 'row', id, f: f.id });
    }
  };
  items.forEach((x, k) => {
    put(k);
    out.push(x);
  });
  put(items.length);
  return out;
}

/** What a list shows, as her order holds it: each row not in a folder by its id and each folder by its entry, in the
 *  list's order (a drag's new order starts from this). */
export function shownOrder(items: readonly { t: string; id: string; f?: string }[]): string[] {
  const out: string[] = [];
  for (const x of items) {
    if (x.t === 'fd') out.push(folderEntry(x.id.slice(3)));
    else if (x.t === 'row' && inOf(x) === null) out.push(x.id);
  }
  return out;
}

/** An entry her order may keep: a thread the app knows, or a folder she has. */
export const keepsEntry = (known: (id: string) => boolean, folders: readonly ThreadFolder[]) => (x: string) => {
  const f = entryFolder(x);
  return f === null ? known(x) : folders.some((y) => y.id === f);
};

/** What a folder's threads are doing, for its second line: the most pressing first, at most two parts. */
export type State = 'ask' | 'run' | 'failed' | 'need' | 'working' | 'review' | 'replied' | 'done' | 'idle';
export type Part = { k: State | 'empty'; n: number };
/** Round 28 (item 123): an agent that ended its turn has Replied; a thread she put away is Done. */
export function summary(states: readonly State[]): Part[] {
  if (!states.length) return [{ k: 'empty', n: 0 }];
  const count = new Map<string, number>();
  for (const s of states) count.set(s, (count.get(s) ?? 0) + 1);
  const order = ['run', 'ask', 'need', 'failed', 'working', 'review', 'replied'] as const;
  const parts: Part[] = order.filter((k) => count.has(k)).map((k) => ({ k, n: count.get(k)! }));
  if (parts.length) return parts.slice(0, 2);
  if ((count.get('done') ?? 0) === states.length) return [{ k: 'done', n: states.length }];
  return [{ k: 'idle', n: count.get('idle') ?? 0 }];
}
