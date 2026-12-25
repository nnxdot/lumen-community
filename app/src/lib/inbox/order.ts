// Round 27 (lane lists, Sam's 96: "allow me to drag threads around in inbox and thread view"): her own order of a
// place's threads. Pure: what the app knows comes in as functions, so the tests need no app.
// - Her order is one list of thread ids for each place (the Inbox, Threads), whatever the grouping: each group shows
//   its threads in that order, a thread she has not placed yet (a new one) at the top, in the usual order.
// - A thread moves within its own part of the list (a zone): its group, and in it the pinned or the rest. It goes into
//   another zone only where the app can really change that about it: pinning (into or out of Pinned, or the pinned
//   part of its group), and a project's folders (into another folder of its own project, or out of one). A thread
//   never changes project, computer, agent or state by a drop: those zones refuse it, and it stays in its own.

/** At most this many ids kept for a place (the engine refuses more; lumen-proto `list_order.rs`). */
export const ORDER_MAX = 2000;
const SEP = "\n";

/** A row's zone in Threads grouped by project (the app's own list): Pinned, Archived, or a project and its folder. */
export function projectZone(s: { pinned?: boolean; archived?: boolean; projectId?: string; folder?: string } | undefined): string {
  if (s?.archived) return "arch";
  if (s?.pinned) return "pin";
  const p = s?.projectId ?? "";
  return `p\n${p}\n${p ? (s?.folder ?? "") : ""}`;
}
/** A row's zone under a group's head (every other grouping, and the Inbox): the head, and pinned or not. */
export function headZone(head: string, pinned: boolean): string {
  return `g\n${head}\n${pinned ? "pin" : ""}`;
}

/** Round 28 (lane folders, Sam's 105): the zone of the threads inside one of her folders. */
export const folderZone = (fid: string) => `fd\n${fid}`;
/** The folder a zone is inside, or null. */
export const zoneFolder = (z: string) => (z.startsWith("fd" + SEP) ? z.slice(3) : null);

/** Each row's zone, in the list's order (null for what is not a row): `zoneOf` is given the row and the head it is under.
 *  Round 28: a row in one of her folders is in that folder's zone, and a folder's row is no head. */
export function zonesOf(items: readonly { t: string; id: string; f?: string }[], zoneOf: (id: string, head: string) => string): (string | null)[] {
  let head = "top";
  return items.map((x) => {
    if (x.t === "row") return typeof x.f === "string" ? folderZone(x.f) : zoneOf(x.id, head);
    if (x.t !== "kids" && x.t !== "fd") head = x.id;
    return null;
  });
}

/** The list with each zone's rows in her order: a row not in it (new) first, in the order the list had. */
export function byHer<T extends { t: string; id: string; f?: string }>(items: readonly T[], order: readonly string[] | undefined, zoneOf: (id: string, head: string) => string): T[] {
  if (!order?.length) return [...items];
  const rank = new Map<string, number>();
  for (let i = 0; i < order.length; i++) rank.set(order[i], i);
  const out: T[] = [];
  let run: T[] = [];
  let zone: string | null = null;
  let head = "top";
  const cmp = (a: T, b: T) => (rank.get(a.id) ?? -1) - (rank.get(b.id) ?? -1);
  const flush = () => {
    const len = run.length;
    if (len === 0) return;
    if (len === 1) {
      out.push(run[0]);
    } else {
      // JS Array.prototype.sort is guaranteed stable (ES2019+), preserving original index order on equal ranks.
      run.sort(cmp);
      for (let k = 0; k < len; k++) out.push(run[k]);
    }
    run.length = 0;
  };
  for (let i = 0; i < items.length; i++) {
    const x = items[i];
    let z: string | null;
    if (x.t === "row") {
      z = typeof x.f === "string" ? folderZone(x.f) : zoneOf(x.id, head);
    } else {
      if (x.t !== "kids" && x.t !== "fd") head = x.id;
      z = null;
    }
    if (z === null || z !== zone) flush();
    zone = z;
    if (z === null) out.push(x);
    else run.push(x);
  }
  flush();
  return out;
}

export interface Can {
  pin: boolean;
  folders: boolean;
}
/** `into` (round 28): into one of her folders, or (null) out of its folder, back to the list. */
export type Change = { pinned?: boolean; folder?: string; into?: string | null };

/** What a drop from zone `from` into zone `to` changes about the thread `s`: {} for nothing (the same zone), or null
 *  where the drop can't be (another project, computer, agent, state or day; Archived). */
export function moveChange(from: string, to: string, s: { projectId?: string; folder?: string } | undefined, can: Can): Change | null {
  if (from === to) return {};
  if (from === "arch" || to === "arch") return null;
  // Round 28: into one of her folders from anywhere, and out of one into any part of the list (its own part there
  // is where it shows).
  const tf = zoneFolder(to);
  if (tf !== null) return { into: tf };
  if (zoneFolder(from) !== null) return { into: null };
  const [fk, fa, fb] = from.split(SEP);
  const [tk, ta, tb] = to.split(SEP);
  // Threads by project: into Pinned pins it; out of Pinned only into its own project (and a folder of it, or none).
  if (to === "pin") return fk === "p" && can.pin ? { pinned: true } : null;
  if (from === "pin") {
    if (tk !== "p" || !can.pin || ta !== (s?.projectId ?? "")) return null;
    if (tb === (ta ? (s?.folder ?? "") : "")) return { pinned: false };
    return can.folders && ta ? { pinned: false, folder: tb } : null;
  }
  if (fk === "p" && tk === "p") return fa === ta && ta && can.folders ? { folder: tb } : null;
  // Under a group's head: pinned or not, within the same group.
  if (fk === "g" && tk === "g" && fa === ta && fb !== tb) return can.pin ? { pinned: tb === "pin" } : null;
  return null;
}

/** Her new order after `id` is put before `before` (or after `after`; neither: first): what the list shows, in the order
 *  it shows it, then what she placed that it doesn't show now (a folded group, another filter), capped. */
export function reorder(shown: readonly string[], kept: readonly string[] | undefined, id: string, before: string | null, after: string | null, known?: (id: string) => boolean): string[] {
  const seen = new Set<string>([id]);
  const base: string[] = [];
  for (const x of [...shown, ...(kept ?? [])]) {
    if (seen.has(x) || (known && !known(x))) continue;
    seen.add(x);
    base.push(x);
  }
  let i = before !== null ? base.indexOf(before) : after !== null ? base.indexOf(after) + 1 : 0;
  if (i < 0) i = 0;
  base.splice(i, 0, id);
  return base.slice(0, ORDER_MAX);
}

/** A slot a dragged row may land in: before a row, or at the end of a zone (after its last row). */
export interface Slot {
  zone: string;
  /** The item index it goes in front of (the list's length at its end). */
  at: number;
  before: string | null;
  after: string | null;
}
/** Every slot of the zones a row may go to from `from`, in the list's order. Kids (helpers) stay with their row. */
export function slotsOf(items: readonly { t: string; id: string }[], zones: readonly (string | null)[], id: string, may: (zone: string) => boolean): Slot[] {
  const out: Slot[] = [];
  let cur: { zone: string; last: string | null; end: number } | null = null;
  const close = () => {
    if (cur) out.push({ zone: cur.zone, at: cur.end, before: null, after: cur.last });
    cur = null;
  };
  items.forEach((x, i) => {
    if (x.t === "kids") {
      if (cur) cur.end = i + 1;
      return;
    }
    const z = zones[i];
    if (cur && z !== cur.zone) close();
    if (z === null || !may(z)) return;
    cur ??= { zone: z, last: null, end: i + 1 };
    if (x.id !== id) {
      out.push({ zone: z, at: i, before: x.id, after: null });
      cur.last = x.id;
    }
    cur.end = i + 1;
  });
  close();
  return out;
}

/** The rows of `zone` around `id`, for a key's move: the row before it and the row after it in the same zone. */
export function neighbours(items: readonly { t: string; id: string }[], zones: readonly (string | null)[], id: string): { prev: string | null; next: string | null } {
  const i = items.findIndex((x) => x.t === "row" && x.id === id);
  if (i < 0) return { prev: null, next: null };
  const z = zones[i];
  let prev: string | null = null;
  let next: string | null = null;
  for (let j = i - 1; j >= 0; j--) {
    if (items[j].t === "kids") continue;
    if (zones[j] === z) prev = items[j].id;
    break;
  }
  for (let j = i + 1; j < items.length; j++) {
    if (items[j].t === "kids") continue;
    if (zones[j] === z) next = items[j].id;
    break;
  }
  return { prev, next };
}

const ID_MAX = 200;
/** Her order as the engine keeps it (lumen-proto `list_order.rs`): each id trimmed, kept once (its first place), a
 *  place with none left out; null for an id that can't be one, or more than ORDER_MAX in a place. */
export function tidyOrders(o: { inbox?: string[]; threads?: string[] } | undefined): { inbox?: string[]; threads?: string[] } | null {
  const out: { inbox?: string[]; threads?: string[] } = {};
  for (const p of ["inbox", "threads"] as const) {
    const l = o?.[p];
    if (!l) continue;
    if (!Array.isArray(l)) return null;
    const seen = new Set<string>();
    for (const raw of l) {
      const id = typeof raw === "string" ? raw.trim() : "";
      if (!id || [...id].length > ID_MAX || /[\u0000-\u001f\u007f]/.test(id)) return null;
      seen.add(id);
    }
    if (seen.size > ORDER_MAX) return null;
    if (seen.size) out[p] = [...seen];
  }
  return out;
}
