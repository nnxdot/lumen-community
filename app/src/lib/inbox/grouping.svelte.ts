// Round 27 (lane lists, Sam's 74 and 75; drawings r27-notes/7-grouping.html and 8-inbox-no-changed.html): each place's
// grouping on this device (the Inbox starts on State, Threads on Project), and the lists' items as grouped, worked out
// once for each change to what they read. A computer's list, the phone's and the Fold's draw these items, and J and K
// walk their rows (app.listOrder asks groupedOrder). Kept in this device's storage as the density is, never sent.
import type { App, ThreadRow } from "../state/app.svelte";
import type * as P from "../protocol/types";
import { WF1 } from "../words-filing-first";
import { DONE_FOLD, groupOf, inboxGroups, isWorking, split, type Group, type GroupItem } from "./groups";
import { DAY_KEYS, dayOf, dayStartsShut, foldKey, keyGroups, rowsOf, withKids, type GPlace, type GroupBy, type GroupedRow, type KeyHead, type Kids } from "./grouping";
import { byHer, headZone, projectZone, zonesOf } from "./order";
import { herOrder } from "./order.svelte";
// Round 28 (lane folders, Sam's 105): her folders, rows of the list wherever she put them (folders/model.ts).
import { foldersOf, openState } from "../folders/store.svelte";
import { inFolders, withFolders, type FolderItem, type InRow } from "../folders/model";

export type { GPlace, GroupBy } from "./grouping";

export interface Choice {
  by: GroupBy;
  /** Helpers under the thread that started them. */
  helpers: boolean;
  /** The group with the most waiting on her first. */
  waiting: boolean;
}
const KEY = "lumen.grouping";
const START: Record<GPlace, Choice> = {
  inbox: { by: "state", helpers: true, waiting: false },
  threads: { by: "project", helpers: true, waiting: false },
};
const BYS = new Set<GroupBy>(["state", "project", "computer", "agent", "day", "none"]);

function read(): Record<GPlace, Choice> {
  const out = { inbox: { ...START.inbox }, threads: { ...START.threads } };
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "null");
    for (const p of ["inbox", "threads"] as const) {
      const c = v?.[p];
      if (!c || typeof c !== "object") continue;
      if (BYS.has(c.by)) out[p].by = c.by;
      if (typeof c.helpers === "boolean") out[p].helpers = c.helpers;
      if (typeof c.waiting === "boolean") out[p].waiting = c.waiting;
    }
  } catch {
    /* none kept, or storage refused: how each place starts */
  }
  return out;
}

export const grouping = $state(read());

export function setGrouping(place: GPlace, c: Partial<Choice>) {
  Object.assign(grouping[place], c);
  try {
    localStorage.setItem(KEY, JSON.stringify(grouping));
  } catch {
    /* a page with no storage keeps it for this visit only */
  }
}

/** The place whose grouping a list shows: the Machines place lists the Inbox. */
// Inbox's All filter reuses saved project groups and folder order.
export const listPlace = (app: App) => app.inboxSubset ? null :
  app.nav === 'inbox' && app.inboxScope === 'All' ? 'threads' : placeOf(app.nav);
export const placeOf = (nav: string): GPlace | null => (nav === "threads" ? "threads" : nav === "inbox" || nav === "machines" ? "inbox" : null);

/** Every item a grouped list draws. */
export type ListItem =
  | GroupItem
  | GroupedRow
  | KeyHead
  | Kids
  | FolderItem
  | InRow
  | { t: "gh"; id: string; label: string; color?: string; pid?: string; n?: number; pin?: boolean; z?: number }
  | { t: "fold"; id: string; label: string; n: number; key: string; open: boolean; pid?: string };

/** How many of its own helpers a thread's run waits on (its sub-agents, commands it left running, watches). */
export function helperCount(s: P.ThreadShell | undefined): number {
  const w = s?.waitingOn;
  return w ? (w.agents ?? 0) + (w.commands ?? 0) + (w.watches ?? 0) : 0;
}

// Helpers Lumen started beside a thread (side threads of kind "helper", screens/side/side.svelte.ts): known for a thread
// that has been opened. The module comes with the thread's screen; the list reads it once it is there.
type SideMod = typeof import("../screens/side/side.svelte");
const side = $state<{ m: SideMod | null }>({ m: null });
let sideAsked = false;
export function loadSide() {
  if (sideAsked) return;
  sideAsked = true;
  void import("../screens/side/side.svelte").then((m) => (side.m = m), () => (sideAsked = false));
}
export function sideHelpers(app: App, owner: string): P.ThreadShell[] {
  return side.m?.sidesOf(app).byOwner.get(owner)?.filter((s) => s.sideOf?.kind === "helper") ?? [];
}
export { side as sideStore };

/** The day's start (local midnight), moved on when the day changes while the app is open. */
const day = $state({ start: midnight() });
function midnight() {
  const d = new Date();
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}
let ticking = false;
function dayStart() {
  if (!ticking && typeof window !== "undefined") {
    ticking = true;
    setInterval(() => {
      const m = midnight();
      if (m !== day.start) day.start = m;
    }, 60_000);
  }
  return day.start;
}

class Grouped {
  constructor(private app: App) {}
  private pass = (ids: readonly string[]) => (this.app.filter ? ids.filter((id) => this.app.passes(id)) : [...ids]);
  private shell = (id: string) => this.app.shells.get(id);
  private needs = (id: string) => groupOf(this.shell(id)) === "need";

  /** What a way of grouping reads of the app (tracked: read before the shells are peeked at). */
  private how(by: GroupBy) {
    const a = this.app;
    const s = this.shell;
    if (by === "project") return { keyOf: (id: string) => s(id)?.projectId ?? "", order: [...a.projects.map((p) => p.id), ""] };
    if (by === "computer") return { keyOf: (id: string) => s(id)?.machineId ?? "", order: [...a.machines].sort((x, y) => Number(y.self) - Number(x.self)).map((m) => m.id) };
    if (by === "agent") return { keyOf: (id: string) => s(id)?.agentId ?? "", order: a.agents.map((x) => x.id) };
    if (by === "day") {
      const start = dayStart();
      return { keyOf: (id: string) => dayOf(s(id)?.updatedAt ?? 0, start), order: [...DAY_KEYS] };
    }
    return { keyOf: (id: string) => groupOf(s(id)) ?? "other", order: ["need", "working", "changed", "done", "other"] };
  }
  /** Which rows have helpers under them, or null with the switch off. */
  private kids(place: GPlace) {
    if (!grouping[place].helpers) return null;
    // The chosen thread's own helpers are known only once the side module is there (a thread was opened).
    const sel = side.m ? this.app.sel : null;
    const selHas = !!sel && sideHelpers(this.app, sel).length > 0;
    return (id: string) => helperCount(this.shell(id)) > 0 || (selHas && id === sel);
  }

  /** Round 28 (Sam's 105): her folders as a place shows them (none: null): what the place shows, and the threads drawn
   *  in a folder rather than in their group. */
  private folders(fs: ReturnType<typeof foldersOf>, shows: (id: string) => boolean) {
    if (!fs.length) return null;
    // Read here, where the list's derived tracks it: which folders are open on this device.
    const opened = openState();
    return { fs, shows, opened, inF: inFolders({ folders: fs, shows }) };
  }
  private withFolders(place: GPlace, out: ListItem[], f: NonNullable<ReturnType<Grouped["folders"]>>): ListItem[] {
    return withFolders(out, { folders: f.fs, shows: f.shows, order: herOrder(this.app, place), open: (id) => f.opened[id] === true, hideEmpty: !!this.app.filter });
  }

  /** Round 27 (Sam's 96): the part of a place's list a row is in, which a drag keeps it to (inbox/order.ts). */
  zoneOf(place: GPlace): (id: string, head: string) => string {
    if (place === "threads" && grouping.threads.by === "project") return (id) => projectZone(this.shell(id));
    // Pinned threads lead their group in Threads and in the Inbox by State; the Inbox's other groupings mix them in.
    if (place === "inbox" && grouping.inbox.by !== "state") return (id, head) => headZone(head, false);
    return (id, head) => headZone(head, !!this.shell(id)?.pinned);
  }
  /** Each item's zone in a place's list as drawn (null for what is not a row). */
  zones(place: GPlace, items: readonly ListItem[]) {
    return this.app.peekShells(() => zonesOf(items, this.zoneOf(place)));
  }

  /** The Inbox's items. */
  readonly inbox: ListItem[] = $derived.by(() => {
    const a = this.app;
    const c = grouping.inbox;
    const by = c.by;
    const waitingFirst = c.waiting;
    const flipped = new Set(a.flipped);
    const doneOpen = flipped.has(DONE_FOLD);
    const l = { need: this.pass(a.need), changed: this.pass(a.changed), done: this.pass(a.done) };
    const how = this.how(by);
    const kids = this.kids("inbox");
    const her = herOrder(a, "inbox");
    const zone = this.zoneOf("inbox");
    // Round 28: a thread in a folder is drawn in it, not in its group.
    const all = new Set([...l.need, ...l.changed, ...l.done]);
    const fo = this.folders(foldersOf(a), (id) => all.has(id));
    const needsInFolder = !!fo && l.need.some((id) => fo.inF.has(id));
    if (fo) for (const k of ["need", "changed", "done"] as const) l[k] = l[k].filter((id) => !fo.inF.has(id));
    return a.peekShells(() => {
      const working = (id: string) => isWorking(this.shell(id));
      const pinned = (id: string) => !!this.shell(id)?.pinned;
      let out: ListItem[];
      if (by === "state") out = inboxGroups(l, working, pinned, doneOpen);
      else {
        const g = split(l, working, pinned);
        const live = [...g.need, ...g.working, ...g.changed];
        out = [];
        if (!g.need.length) out.push({ t: "clear", id: "clear" });
        if (by === "none") for (const id of live) out.push({ t: "row", id });
        else out.push(...keyGroups({ place: "inbox", by, ids: live, ...how, needs: this.needs, waitingFirst, flipped, startsShut: by === "day" ? dayStartsShut : undefined }));
        if (g.done.length) {
          out.push({ t: "grp", id: "g:done", g: "done" as Group, n: g.done.length, open: doneOpen });
          if (doneOpen) for (const id of g.done) out.push({ t: "row", id, g: "done" as Group });
        }
      }
      if (her) out = byHer(out, her, zone);
      if (fo) {
        // Nothing needs her outside the folders, but a folder's thread does: no "nothing needs you" line.
        if (needsInFolder) out = out.filter((x) => x.t !== "clear");
        out = this.withFolders("inbox", out, fo);
      }
      return kids ? withKids(out, kids) : out;
    });
  });

  /** Threads' items. */
  readonly threads: ListItem[] = $derived.by(() => {
    const a = this.app;
    const c = grouping.threads;
    const by = c.by;
    const waitingFirst = c.waiting;
    const flipped = new Set(a.flipped);
    const kids = this.kids("threads");
    const her = herOrder(a, "threads");
    const zone = this.zoneOf("threads");
    const st = a.threadState;
    // Round 28: what Threads shows (a thread archived is in Archived, never in a folder's row), and her folders in it.
    const shows = (id: string) => {
      const s = this.shell(id);
      return !!s && !s.archived && a.passes(id) && (!st || a.stateOf?.(s) === st);
    };
    const fs = foldersOf(a);
    const opened = openState();
    if (by === "project") {
      const rows = a.threadRows();
      void a.all;
      return a.peekShells(() => {
        void opened;
        const fo = this.folders(fs, shows);
        let out = this.byProject(rows, waitingFirst, flipped);
        if (fo) out = this.outOfGroups(out, fo.inF);
        if (her) out = byHer(out, her, zone);
        if (fo) out = this.withFolders("threads", out, fo);
        return kids ? withKids(out, kids) : out;
      });
    }
    const all = a.all;
    void a.filter;
    const how = this.how(by);
    return a.peekShells(() => {
      void opened;
      const fo = this.folders(fs, shows);
      let out = this.threadsBy(fo ? all.filter((id) => !fo.inF.has(id)) : all, st, by, how, waitingFirst, flipped);
      if (her) out = byHer(out, her, zone);
      if (fo) out = this.withFolders("threads", out, fo);
      return kids ? withKids(out, kids) : out;
    });
  });

  /** Round 28: Threads by project with the threads in folders taken out of their project's group (and a project's own
   *  folder, round 9), each head's count less them; a head left with none goes, as Pinned with no pinned thread left. */
  private outOfGroups(items: ListItem[], inF: ReadonlySet<string>): ListItem[] {
    if (!inF.size) return items;
    const less = new Map<string, number>();
    let pins = 0;
    for (const id of inF) {
      const s = this.shell(id);
      if (!s) continue;
      if (s.pinned) {
        pins++;
        continue;
      }
      const p = s.projectId ?? "";
      less.set("p:" + p, (less.get("p:" + p) ?? 0) + 1);
      if (p && s.folder) less.set(`f:${p}:${s.folder}`, (less.get(`f:${p}:${s.folder}`) ?? 0) + 1);
    }
    const pinnedLeft = items.some((x) => x.t === "row" && !inF.has(x.id) && !!this.shell(x.id)?.pinned) || pins === 0;
    const out: ListItem[] = [];
    for (const x of items) {
      if (x.t === "row" && inF.has(x.id)) continue;
      if (x.t === "gk" && x.by === "project") {
        const n = x.n - (less.get("p:" + x.key) ?? 0);
        if (n > 0) out.push({ ...x, n });
        continue;
      }
      if (x.t === "fold" && x.key !== "arch") {
        const n = x.n - (less.get(x.key) ?? 0);
        if (n > 0) out.push({ ...x, n });
        continue;
      }
      if (x.t === "gh" && x.id === "h:pinned" && !pinnedLeft) continue;
      out.push(x);
    }
    return out;
  }

  /** Project (Threads' own): the list as the app builds it, each project's head folding, and with "the most waiting
   *  first" the projects with threads that need her first. Pinned stays first and Archived last. */
  private byProject(rows: ThreadRow[], waitingFirst: boolean, flipped: ReadonlySet<string>): ListItem[] {
    type Block = { head: ThreadRow | null; rows: ThreadRow[]; key: string | null };
    const blocks: Block[] = [];
    for (const r of rows) {
      const top = r.type === "head" && (!r.fold || r.fold === "arch");
      if (top || !blocks.length) blocks.push({ head: top ? r : null, rows: top ? [] : [r], key: top && r.type === "head" && !r.fold && !r.label ? (r.projectId ?? "") : null });
      else blocks[blocks.length - 1].rows.push(r);
    }
    if (waitingFirst) {
      const proj = blocks.filter((b) => b.key !== null);
      const counts = new Map<Block, number>();
      if (proj.length > 1) for (const b of proj) {
        let n = 0;
        for (const r of b.rows) if (r.type === "row" && this.needs(r.id)) n++;
        counts.set(b, n);
      }
      const sorted = proj.sort((x, y) => counts.get(y)! - counts.get(x)!);
      let i = 0;
      for (let n = 0; n < blocks.length; n++) if (blocks[n].key !== null) blocks[n] = sorted[i++];
    }
    const out: ListItem[] = [];
    for (const b of blocks) {
      const h = b.head;
      if (h?.type === "head" && b.key !== null) {
        const fold = foldKey("threads", "project", b.key);
        const open = !flipped.has(fold);
        out.push({ t: "gk", id: h.id, by: "project", key: b.key, n: h.n ?? 0, open, fold });
        if (!open) continue;
      } else if (h?.type === "head") out.push(this.headItem(h));
      for (const r of b.rows) out.push(r.type === "row" ? { t: "row", id: r.id } : this.headItem(r));
    }
    return out;
  }
  private headItem(r: Extract<ThreadRow, { type: "head" }>): ListItem {
    if (r.fold) return { t: "fold", id: r.id, label: r.label ?? "", n: r.n ?? 0, key: r.fold, open: !!r.open, ...(r.fold !== "arch" && r.projectId ? { pid: r.projectId } : {}) };
    return { t: "gh", id: r.id, label: r.label ?? "" };
  }
  /** Threads by State, Computer, Agent, Day or none: every thread the list shows (pinned first), then Archived. */
  private threadsBy(all: readonly string[], st: string | null, by: GroupBy, how: { keyOf: (id: string) => string; order: string[] }, waitingFirst: boolean, flipped: ReadonlySet<string>): ListItem[] {
    const a = this.app;
    const live: string[] = [];
    const pins: string[] = [];
    const arch: string[] = [];
    for (const id of all) {
      if (!a.passes(id)) continue;
      const s = this.shell(id);
      if (!s) continue;
      if (s.archived) {
        if (!st) arch.push(id);
        continue;
      }
      if (st && a.stateOf?.(s) !== st) continue;
      (s.pinned ? pins : live).push(id);
    }
    const ids = [...pins, ...live];
    const out: ListItem[] = [];
    if (by === "none") for (const id of ids) out.push({ t: "row", id });
    else out.push(...keyGroups({ place: "threads", by, ids, ...how, needs: this.needs, waitingFirst, flipped, startsShut: by === "day" ? dayStartsShut : by === "state" ? (k) => k === "done" : undefined }));
    if (arch.length) {
      const open = flipped.has("arch");
      out.push({ t: "fold", id: "h:arch", label: WF1.archived, n: arch.length, key: "arch", open });
      if (open) for (const id of arch) out.push({ t: "row", id });
    }
    return out;
  }
  /** The rows J and K walk, where the grouping is not the place's own. */
  order(place: GPlace): string[] | null {
    const c = grouping[place];
    // Her own order: the list as drawn.
    if (herOrder(this.app, place) || foldersOf(this.app).length) return rowsOf(place === "inbox" ? this.inbox : this.threads);
    if (place === "inbox") return c.by === "state" ? null : rowsOf(this.inbox);
    if (c.by === "project" && !c.waiting && ![...this.app.flipped].some((k) => k.startsWith("g:threads:project:"))) return null;
    return rowsOf(this.threads);
  }
}

const all = new WeakMap<App, Grouped>();
export function grouped(app: App): Grouped {
  let g = all.get(app);
  if (!g) {
    // Made under a root of its own: its lists would otherwise belong to whatever first asked (a list's own derived), and
    // stop following the app when that went (a phone's first screen, before its data came).
    $effect.root(() => {
      g = new Grouped(app);
    });
    // Where effects don't run (the server's build, as the tests have it), there is no owner to escape.
    g ??= new Grouped(app);
    all.set(app, g);
  }
  return g!;
}

/** For app.listOrder: the order J and K walk when a place is grouped other than its own way, else null. */
export function groupedOrder(app: App): string[] | null {
  const p = listPlace(app);
  return p && app.nav !== "machines" ? grouped(app).order(p) : null;
}

/** The fold of a group's head, kept with the list's other folds. */
export function toggleFold(app: App, key: string) {
  if (app.flipped.has(key)) app.flipped.delete(key);
  else app.flipped.add(key);
}
