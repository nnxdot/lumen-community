// Round 26 (lane inbox, Sam's 31; drawing r26-notes/2-inbox.html, her choice B): the Inbox is one list grouped by
// state, no tabs, in the order she acts on it: Needs you, then Working, then Changed, then Done folded at the end. A
// group shows only while it has threads; each head has its count. When nothing needs her, one quiet line says so at
// the top. Pinned threads stay in their state's group (first in it, with a pin beside the title). One rule for the
// computer's list, the phone's and the Fold's, and for the order J and K walk (app.listOrder).
import type { ThreadShell } from "../protocol/types";
import { bucketOf } from "../state/buckets";

export type Group = "need" | "working" | "changed" | "done";
/** Working: its agent runs, or its turn ended while helpers it started still work (R25-WAKE.md). */
export const isWorking = (s: ThreadShell | undefined) => !!s && (s.run === "working" || s.attention.kind === "working");
/** The group a thread shows in, or null where the Inbox doesn't show it (snoozed, archived, idle). */
export function groupOf(s: ThreadShell | undefined): Group | null {
  if (!s) return null;
  const b = bucketOf(s);
  return b === "need" || b === "done" ? b : b === "changed" ? (isWorking(s) ? "working" : "changed") : null;
}
export const GROUPS: readonly Group[] = ["need", "working", "changed", "done"];
/** The Done group's fold, kept with the other folds (app.flipped): in it, Done is open. */
export const DONE_FOLD = "inbox:done";

export type GroupItem =
  | { t: "row"; id: string; g: Group }
  | { t: "grp"; id: string; g: Group; n: number; open: boolean }
  | { t: "clear"; id: string };

export interface InboxLists {
  need: readonly string[];
  changed: readonly string[];
  done: readonly string[];
}

/** A thread in Changed whose agent works, or whose helpers still do, is Working. */
export function split(
  l: InboxLists,
  working: (id: string) => boolean,
  pinned: (id: string) => boolean = () => false,
): Record<Group, string[]> {
  const w: string[] = [];
  const c: string[] = [];
  for (const id of l.changed) (working(id) ? w : c).push(id);
  const pin = (ids: readonly string[]) => {
    const a: string[] = [];
    const b: string[] = [];
    for (const id of ids) (pinned(id) ? a : b).push(id);
    return a.length ? [...a, ...b] : [...ids];
  };
  return { need: pin(l.need), working: pin(w), changed: pin(c), done: [...l.done] };
}

/** The Inbox's items: the quiet line when nothing needs her, then each group with threads, its head and its rows;
 *  Done's rows only while it is open. */
export function inboxGroups(
  l: InboxLists,
  working: (id: string) => boolean,
  pinned: (id: string) => boolean,
  doneOpen: boolean,
): GroupItem[] {
  const g = split(l, working, pinned);
  const out: GroupItem[] = [];
  if (!g.need.length) out.push({ t: "clear", id: "clear" });
  for (const k of GROUPS) {
    const ids = g[k];
    if (!ids.length) continue;
    const open = k !== "done" || doneOpen;
    out.push({ t: "grp", id: "g:" + k, g: k, n: ids.length, open });
    if (open) for (const id of ids) out.push({ t: "row", id, g: k });
  }
  return out;
}

/** The rows in the order the list draws them, for J and K. */
export function groupOrder(
  l: InboxLists,
  working: (id: string) => boolean,
  pinned: (id: string) => boolean,
  doneOpen: boolean,
): string[] {
  const g = split(l, working, pinned);
  return [...g.need, ...g.working, ...g.changed, ...(doneOpen ? g.done : [])];
}

/** The first row of the group after (dir 1) or before (dir -1) the selected row's; from a row that is not its group's
 *  first, going back goes to its own group's first row. Null when there is none that way. */
export function groupJump(
  items: readonly { t: string; id: string; g?: Group }[],
  sel: string | null,
  dir: 1 | -1,
): string | null {
  const firsts: { g: Group | undefined; id: string }[] = [];
  let at = -1;
  let first = false;
  // Round 27 (Sam's 74): a group's head starts a group too, so the arrows go between a project's, a computer's, an
  // agent's or a day's groups as they go between the states.
  let head = false;
  for (const x of items) {
    if (x.t === "grp" || x.t === "gk") head = true;
    if (x.t !== "row") continue;
    if (!firsts.length || head || firsts[firsts.length - 1].g !== x.g) firsts.push({ g: x.g, id: x.id });
    head = false;
    if (x.id === sel) {
      at = firsts.length - 1;
      first = firsts[at].id === x.id;
    }
  }
  if (!firsts.length) return null;
  if (at < 0) return dir === 1 ? firsts[0].id : (firsts[firsts.length - 1]?.id ?? null);
  if (dir === -1 && !first) return firsts[at].id;
  return firsts[at + dir]?.id ?? null;
}

/** The first row of a group, for a key that showed a tab (the command menu's Go to Changed, Go to Done). */
export function groupFirst(items: readonly GroupItem[], g: Group): string | null {
  for (const x of items) if (x.t === "row" && x.g === g) return x.id;
  return null;
}
