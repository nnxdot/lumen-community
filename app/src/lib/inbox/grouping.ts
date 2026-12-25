// Round 27 (lane lists, Sam's 74; drawing r27-notes/7-grouping.html, approved as drawn): how the Inbox and Threads lists
// group their threads. One rule for a computer's list, a phone's and the Fold's, and for the order J and K walk.
// - State (the Inbox's own: Needs you, Working, the changed threads after a gap (75), Done folded), Project, Computer,
//   Agent, Day, or No groups. Each place keeps its own choice (grouping.svelte.ts).
// - Every group folds, its count still in view; Day starts with the older days folded.
// - "The most waiting first": the groups with threads that need her come first, the most first; the rest keep their
//   usual order.
// Pure: what the app knows comes in as functions, so the tests need no app.
import type { Group } from "./groups";

export type GroupBy = "state" | "project" | "computer" | "agent" | "day" | "none";
export const GROUP_BYS: readonly GroupBy[] = ["state", "project", "computer", "agent", "day", "none"];
export type GPlace = "inbox" | "threads";
/** Each way of grouping and its icon, in the menu's order (the drawing's). */
export const BY_ICON: readonly [GroupBy, string][] = [
  ["state", "inbox"],
  ["project", "folder"],
  ["computer", "monitor"],
  ["agent", "terminal"],
  ["day", "calendar-clock"],
  ["none", "align-left"],
];

/** A head of a group made here: the key it groups by and its fold's key in app.flipped. */
export type KeyHead = { t: "gk"; id: string; by: GroupBy; key: string; n: number; open: boolean; fold: string };
export type GroupedRow = { t: "row"; id: string; g?: Group };
export type Kids = { t: "kids"; id: string; owner: string };

/** The day a time falls in, as the Day grouping names it, from the start of today (local midnight, in ms). */
export type DayKey = "today" | "yesterday" | "week" | "month" | "older";
export const DAY_KEYS: readonly DayKey[] = ["today", "yesterday", "week", "month", "older"];
const DAY = 86_400_000;
let cachedToday = Number.NaN;
let cachedWeek = 0;
let cachedMonth = 0;
export function dayOf(t: number, todayStart: number): DayKey {
  if (t >= todayStart) return "today";
  if (t >= todayStart - DAY) return "yesterday";
  if (todayStart !== cachedToday) {
    const d = new Date(todayStart);
    // The week starts on Monday.
    cachedWeek = todayStart - ((d.getDay() + 6) % 7) * DAY;
    cachedMonth = new Date(d.getFullYear(), d.getMonth(), 1).getTime();
    cachedToday = todayStart;
  }
  if (t >= cachedWeek) return "week";
  if (t >= cachedMonth) return "month";
  return "older";
}
/** Today and Yesterday start open; the older days start folded. */
export const dayStartsShut = (k: string) => k === "week" || k === "month" || k === "older";

/** A fold's key in app.flipped, for one place, one way of grouping and one group. */
export const foldKey = (place: GPlace, by: GroupBy, key: string) => `g:${place}:${by}:${key}`;

export interface GroupIn {
  place: GPlace;
  by: GroupBy;
  /** The place's threads in its own order. */
  ids: readonly string[];
  /** The group a thread is in. */
  keyOf: (id: string) => string;
  /** The groups' usual order; a key not in it goes after, in the order met. */
  order: readonly string[];
  needs: (id: string) => boolean;
  waitingFirst: boolean;
  flipped: ReadonlySet<string>;
  startsShut?: (key: string) => boolean;
}

/** The groups' heads and their rows (a folded group's rows left out). */
export function keyGroups(i: GroupIn): (KeyHead | GroupedRow)[] {
  const by = new Map<string, string[]>();
  for (const id of i.ids) {
    const k = i.keyOf(id);
    const g = by.get(k);
    if (g) g.push(id);
    else by.set(k, [id]);
  }
  const rank = new Map<string, number>();
  for (let n = 0; n < i.order.length; n++) rank.set(i.order[n], n);
  const met = [...by.keys()];
  const counts = i.waitingFirst && met.length > 1 ? new Map<string, number>() : null;
  for (let n = 0; n < met.length; n++) {
    const key = met[n];
    if (!rank.has(key)) rank.set(key, i.order.length + n);
    if (counts) {
      let count = 0;
      const list = by.get(key)!;
      for (let j = 0; j < list.length; j++) if (i.needs(list[j])) count++;
      counts.set(key, count);
    }
  }
  const keys = counts
    ? met.sort((a, b) => (counts.get(b) ?? 0) - (counts.get(a) ?? 0) || rank.get(a)! - rank.get(b)!)
    : met.sort((a, b) => rank.get(a)! - rank.get(b)!);
  const out: (KeyHead | GroupedRow)[] = [];
  for (const k of keys) {
    const ids = by.get(k)!;
    const fold = foldKey(i.place, i.by, k);
    const open = (i.startsShut?.(k) ?? false) === i.flipped.has(fold);
    out.push({ t: "gk", id: `gk:${i.by}:${k}`, by: i.by, key: k, n: ids.length, open, fold });
    if (open) for (const id of ids) out.push({ t: "row", id });
  }
  return out;
}

/** The rows of a list's items, in order: the order J and K walk. */
export const rowsOf = (items: readonly { t: string; id: string }[]) => items.flatMap((x) => (x.t === "row" ? [x.id] : []));

/** "Helpers under their thread": after each row whose thread has helpers, one item for them. */
export function withKids<T extends { t: string; id: string }>(items: readonly T[], has: (id: string) => boolean): (T | Kids)[] {
  const out: (T | Kids)[] = [];
  for (const x of items) {
    out.push(x);
    if (x.t === "row" && has(x.id)) out.push({ t: "kids", id: "kids:" + x.id, owner: x.id });
  }
  return out;
}
