// Round 27 (lane lists; docs/reports/R27-LISTS.md): Sam's 65 (the chosen row a raised card, no colour), 66 (the list's
// + key opens New thread on every place), 74 (grouping the Inbox and Threads) and 75 (the Inbox without Changed's
// heading, and no Mark read), and 96 (dragging threads into her own order).
import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { flushSync } from "svelte";
import { dayOf, dayStartsShut, foldKey, keyGroups, rowsOf, withKids } from "../src/lib/inbox/grouping";
import { grouped, grouping, setGrouping } from "../src/lib/inbox/grouping.svelte";
import { groupJump, groupOf, inboxGroups } from "../src/lib/inbox/groups";
import { App } from "../src/lib/state/app.svelte";
import { MockEngine, ROUND2 } from "../src/lib/engine/mock/MockEngine";
import { byHer, headZone, moveChange, neighbours, projectZone, reorder, slotsOf, tidyOrders, zonesOf, ORDER_MAX } from "../src/lib/inbox/order";
import { herOrder, setHerOrder } from "../src/lib/inbox/order.svelte";
import { keyMove, land } from "../src/lib/inbox/drag";
import { world } from "../src/lib/engine/mock/sets";

const lib = path.join(__dirname, "../src/lib");
const read = (f: string) => fs.readFileSync(path.join(lib, f), "utf8");
const shown = (xs: { t: string; id: string; key?: string; n?: number; open?: boolean }[]) => xs.map((x) => (x.t === "gk" ? `[${x.key} ${x.n}${x.open ? "" : " shut"}]` : x.t === "row" ? x.id : x.t));

describe("74: groups by a key", () => {
  const key: Record<string, string> = { a1: "a", a2: "a", b1: "b", c1: "c", c2: "c", c3: "c" };
  const base = { place: "inbox" as const, by: "project" as const, ids: ["c1", "a1", "b1", "a2", "c2", "c3"], keyOf: (id: string) => key[id], order: ["a", "b", "c"], needs: (id: string) => id === "c2" || id === "c3" || id === "b1", waitingFirst: false, flipped: new Set<string>() };
  it("each group in its usual order, its threads in the place's order, each head with its count", () => {
    expect(shown(keyGroups(base))).toEqual(["[a 2]", "a1", "a2", "[b 1]", "b1", "[c 3]", "c1", "c2", "c3"]);
  });
  it("a key the order doesn't know goes after, in the order met", () => {
    expect(shown(keyGroups({ ...base, order: ["b"] }))).toEqual(["[b 1]", "b1", "[c 3]", "c1", "c2", "c3", "[a 2]", "a1", "a2"]);
  });
  it("the most waiting first: groups with threads that need her lead, the most first; the rest keep their order", () => {
    expect(shown(keyGroups({ ...base, waitingFirst: true }))).toEqual(["[c 3]", "c1", "c2", "c3", "[b 1]", "b1", "[a 2]", "a1", "a2"]);
  });
  it("every group folds, its count still shown; a fold is kept per place and way of grouping", () => {
    const f = new Set([foldKey("inbox", "project", "c")]);
    expect(shown(keyGroups({ ...base, flipped: f }))).toEqual(["[a 2]", "a1", "a2", "[b 1]", "b1", "[c 3 shut]"]);
    expect(shown(keyGroups({ ...base, place: "threads", flipped: f }))).toContain("c3");
    expect(rowsOf(keyGroups({ ...base, flipped: f }))).toEqual(["a1", "a2", "b1"]);
  });
  it("Day: Today and Yesterday open, the older days folded until opened", () => {
    expect(["today", "yesterday", "week", "month", "older"].map(dayStartsShut)).toEqual([false, false, true, true, true]);
    const g = keyGroups({ ...base, by: "day", startsShut: dayStartsShut, keyOf: (id) => (id.startsWith("a") ? "today" : "week"), order: ["today", "week"] });
    expect(shown(g)).toEqual(["[today 2]", "a1", "a2", "[week 4 shut]"]);
    const opened = keyGroups({ ...base, by: "day", startsShut: dayStartsShut, keyOf: (id) => (id.startsWith("a") ? "today" : "week"), order: ["today", "week"], flipped: new Set([foldKey("inbox", "day", "week")]) });
    expect(shown(opened)).toContain("c3");
  });
  it("which day a time is in, from local midnight", () => {
    const today = new Date(2026, 11, 10).getTime(); // a Thursday
    const h = 3_600_000;
    expect(dayOf(today + h, today)).toBe("today");
    expect(dayOf(today - h, today)).toBe("yesterday");
    expect(dayOf(today - 2 * 24 * h, today)).toBe("week"); // Tuesday
    expect(dayOf(today - 5 * 24 * h, today)).toBe("month"); // the Saturday before
    expect(dayOf(new Date(2026, 10, 20).getTime(), today)).toBe("older");
  });
  it("helpers under their thread: one item after each row that has them, never a row J and K walk", () => {
    const xs = withKids([{ t: "gk", id: "h" }, { t: "row", id: "x" }, { t: "row", id: "y" }], (id) => id === "x");
    expect(xs.map((x) => x.id)).toEqual(["h", "x", "kids:x", "y"]);
    expect(rowsOf(xs)).toEqual(["x", "y"]);
  });
  it("the left and right arrows go between groups by any key", () => {
    const g = keyGroups(base);
    expect(groupJump(g, "a2", 1)).toBe("b1");
    expect(groupJump(g, "b1", 1)).toBe("c1");
    expect(groupJump(g, "c2", -1)).toBe("c1");
  });
});

const fresh = async () => {
  const a = new App(new MockEngine(world("demo"), { still: true }));
  a.layout = "computer";
  await a.connect();
  await new Promise((r) => setTimeout(r, 30));
  return a;
};

describe("74: the app's lists as grouped", () => {
  it("each place keeps its own choice: the Inbox starts on State, Threads on Project", () => {
    expect(grouping.inbox.by).toBe("state");
    expect(grouping.threads.by).toBe("project");
  });
  it("the Inbox by project: heads in the projects' order, J and K walk the rows as drawn, Done folded at the end", async () => {
    const a = await fresh();
    setGrouping("inbox", { by: "project" });
    flushSync();
    const items = grouped(a).inbox;
    const heads = items.flatMap((x) => (x.t === "gk" ? [x.key] : []));
    const rank = (k: string) => (k ? a.projects.findIndex((p) => p.id === k) : a.projects.length);
    for (let i = 1; i < heads.length; i++) expect(rank(heads[i])).toBeGreaterThan(rank(heads[i - 1]));
    expect(heads.length).toBeGreaterThan(1);
    expect(a.listOrder()).toEqual(rowsOf(items));
    for (const x of items) if (x.t === "row") expect(groupOf(a.shells.get(x.id))).not.toBe("done");
    expect(items.some((x) => x.t === "grp" && x.g === "done" && !x.open)).toBe(a.done.length > 0);
    setGrouping("inbox", { by: "state" });
    a.dispose();
  });
  it("Threads by agent, by computer, by day and with no groups list every thread once, and J and K follow", async () => {
    const a = await fresh();
    a.setNav("threads");
    const own = [...a.listOrder()].sort();
    for (const by of ["agent", "computer", "day", "none", "state"] as const) {
      setGrouping("threads", { by });
      flushSync();
      const order = a.listOrder();
      // Day starts with the older days folded; open every fold to see them all.
      for (const x of grouped(a).threads) if (x.t === "gk" && !x.open) a.flipped.add(x.fold);
      flushSync();
      const all = rowsOf(grouped(a).threads);
      expect([...all].sort(), by).toEqual(own);
      expect(new Set(all).size).toBe(all.length);
      if (by === "agent") for (const x of grouped(a).threads) if (x.t === "gk") expect(a.agent(x.key)).toBeTruthy();
      expect(order.every((id) => all.includes(id))).toBe(true);
      a.flipped.clear();
    }
    setGrouping("threads", { by: "project" });
    a.dispose();
  });
  it("Threads by project: a project's head folds, and J and K skip what it hides", async () => {
    const a = await fresh();
    a.setNav("threads");
    flushSync();
    const head = grouped(a).threads.find((x) => x.t === "gk");
    expect(head?.t).toBe("gk");
    if (head?.t !== "gk") return;
    a.flipped.add(head.fold);
    flushSync();
    const after = grouped(a).threads;
    const at = after.findIndex((x) => x.id === head.id);
    expect(after[at + 1]?.t === "row").toBe(false);
    expect(a.listOrder()).toEqual(rowsOf(after));
    a.dispose();
  });
});

describe("75: the Inbox without Changed's heading", () => {
  it("the changed threads keep their place between Working and Done; their head draws only a gap and no Mark read", () => {
    const xs = inboxGroups({ need: ["n"], changed: ["c"], done: ["d"] }, () => false, () => false, false);
    expect(xs.map((x) => x.id)).toEqual(["g:need", "n", "g:changed", "c", "g:done"]);
    const head = read("inbox/GroupHead.svelte");
    expect(head).toMatch(/g === 'changed'[\s\S]*class="r27gap"/);
    expect(head.split("</script>")[1]).not.toMatch(/markRead|r26act|Mark read/);
  });
});

describe("66: the + key opens New thread on every place", () => {
  it("from Schedules, Spending and the Repository on a computer it opens over the Inbox", async () => {
    const a = await fresh();
    for (const go of [() => a.setNav("schedules"), () => a.setNav("spend"), () => (a.view = "git")]) {
      go();
      a.startNew();
      expect(a.newOpen).toBe(true);
      expect(a.nav).toBe("inbox");
      expect(a.view).not.toBe("git");
      a.newOpen = false;
    }
    a.dispose();
  });
  it("a computer chosen in the filter starts it on that computer", async () => {
    const a = await fresh();
    const m = a.machines.find((x) => !a.projects.some((p) => p.machineId === x.id)) ?? a.machines[0];
    a.setFilter({ machineId: m.id }, "inbox");
    a.startNew();
    const p = a.project(a.newThread?.projectId);
    if (p) expect(p.machineId).toBe(m.id);
    else expect(a.newThread?.machineId).toBe(m.id);
    a.dispose();
  });
  it("every + key goes through the place's own way in", () => {
    for (const f of ["places/PlaceBar.svelte", "phone/TabBar.svelte", "phone/FoldStrip.svelte"]) expect(read(f), f).toMatch(/newHere\(app\)/);
  });
});

describe("65: the chosen row is a raised card, no colour", () => {
  const rules = (css: string, sel: RegExp) => [...css.matchAll(/([^{}]+)\{([^}]*)\}/g)].filter((m) => sel.test(m[1])).map((m) => m[2]);
  it("no chosen row's rule keeps the accent's tint or the 2.5 px bar", () => {
    for (const f of ["styles/shell.css", "styles/r14-solar.css", "places/places.css", "styles/inbox.css", "styles/r10-join.css", "phone/solar.css"]) {
      for (const body of rules(read(f), /\.(ir|pr)(\.r1[04])?\.sel\b/)) {
        expect(body, f).not.toMatch(/inset 2\.5px/);
        expect(body, f).not.toMatch(/var\(--(color-)?sel\)/);
      }
    }
    expect(read("styles/shell.css")).toMatch(/\.ir\.sel \{\s*background: var\(--color-raise\);\s*box-shadow: var\(--sel-card\);/);
  });
  it("the files this lane added have no colour of their own", () => {
    for (const f of ["inbox/grouping.css", "inbox/GroupFold.svelte", "inbox/GroupKey.svelte", "inbox/Kids.svelte", "inbox/GroupSheet.svelte", "inbox/GroupHead.svelte"]) {
      expect(read(f), f).not.toMatch(/#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(/);
    }
  });
});

describe("96: her own order, by dragging", () => {
  const head = (id: string, h: string) => headZone(h, id.startsWith("p"));
  const items = [
    { t: "gk", id: "g1" },
    { t: "row", id: "p1" },
    { t: "row", id: "a" },
    { t: "row", id: "b" },
    { t: "kids", id: "kids:b" },
    { t: "row", id: "c" },
    { t: "gk", id: "g2" },
    { t: "row", id: "d" },
    { t: "row", id: "e" },
  ];
  it("each group shows its threads in her order; one she hasn't placed (new) comes first; pinned stay first", () => {
    const rows = items.filter((x) => x.t !== "kids");
    const o = byHer(rows, ["c", "a", "e", "d", "p1"], head);
    expect(o.map((x) => x.id)).toEqual(["g1", "p1", "b", "c", "a", "g2", "e", "d"]);
    expect(byHer(rows, undefined, head)).toEqual(rows);
  });
  it("the zones: a group's head and pinned or not; Threads by project: Pinned, Archived, a project and its folder", () => {
    expect(zonesOf(items, head)).toEqual([null, headZone("g1", true), headZone("g1", false), headZone("g1", false), null, headZone("g1", false), null, headZone("g2", false), headZone("g2", false)]);
    expect(projectZone({ pinned: true, projectId: "x" })).toBe("pin");
    expect(projectZone({ archived: true, pinned: true })).toBe("arch");
    expect(projectZone({ projectId: "x", folder: "f" })).not.toBe(projectZone({ projectId: "x" }));
    expect(projectZone({ folder: "f" })).toBe(projectZone({}));
  });
  it("a drop changes only what the app can change: pinned, and a folder of the thread's own project", () => {
    const all = { pin: true, folders: true };
    const s = { projectId: "x", folder: "f" };
    const px = projectZone({ projectId: "x" }),
      pxf = projectZone(s),
      pxg = projectZone({ projectId: "x", folder: "g" }),
      py = projectZone({ projectId: "y" });
    expect(moveChange(pxf, pxf, s, all)).toEqual({});
    expect(moveChange(pxf, "pin", s, all)).toEqual({ pinned: true });
    expect(moveChange("pin", pxf, s, all)).toEqual({ pinned: false });
    expect(moveChange("pin", px, s, all)).toEqual({ pinned: false, folder: "" });
    expect(moveChange(pxf, pxg, s, all)).toEqual({ folder: "g" });
    expect(moveChange(pxf, px, s, all)).toEqual({ folder: "" });
    // Never another project, Archived, or a folder without the feature.
    expect(moveChange(pxf, py, s, all)).toBeNull();
    expect(moveChange("pin", py, s, all)).toBeNull();
    expect(moveChange(pxf, "arch", s, all)).toBeNull();
    expect(moveChange(pxf, pxg, s, { pin: true, folders: false })).toBeNull();
    expect(moveChange(pxf, "pin", s, { pin: false, folders: true })).toBeNull();
    // Under a group's head: pinned or not in the same group; never another group (project, computer, agent, state, day).
    expect(moveChange(headZone("g1", false), headZone("g1", true), s, all)).toEqual({ pinned: true });
    expect(moveChange(headZone("g1", false), headZone("g2", false), s, all)).toBeNull();
  });
  it("the slots a row may land in: its zone's, and only those of zones that can take it; helpers stay with their row", () => {
    const z = zonesOf(items, head);
    const own = headZone("g1", false);
    const sl = slotsOf(items, z, "b", (x) => x === own);
    expect(sl.map((x) => [x.at, x.before, x.after])).toEqual([
      [2, "a", null],
      [5, "c", null],
      [6, null, "c"],
    ]);
    // The row last in its zone: the end slot is after the row before it, past its helpers.
    const sc = slotsOf(items, z, "c", (x) => x === own);
    expect(sc.at(-1)).toEqual({ zone: own, at: 6, before: null, after: "b" });
    expect(neighbours(items, z, "b")).toEqual({ prev: "a", next: "c" });
    expect(neighbours(items, z, "a")).toEqual({ prev: null, next: "b" });
    expect(neighbours(items, z, "d")).toEqual({ prev: null, next: "e" });
  });
  it("her new order: what the list shows as it shows it, then what she placed that it doesn't show, capped", () => {
    expect(reorder(["a", "b", "c"], ["x", "c"], "c", "a", null)).toEqual(["c", "a", "b", "x"]);
    expect(reorder(["a", "b", "c"], undefined, "a", null, "c")).toEqual(["b", "c", "a"]);
    expect(reorder(["a", "b"], ["gone"], "b", "a", null, (id) => id !== "gone")).toEqual(["b", "a"]);
    expect(reorder(Array.from({ length: ORDER_MAX + 5 }, (_, i) => `t${i}`), undefined, "t3", null, null)).toHaveLength(ORDER_MAX);
  });
  it("kept as the engine keeps it: trimmed, each once, an empty place left out, a wrong id refused", () => {
    expect(tidyOrders({ inbox: [" a", "b", "a"], threads: [] })).toEqual({ inbox: ["a", "b"] });
    expect(tidyOrders({ inbox: [""] })).toBeNull();
    expect(tidyOrders({ threads: ["a\nb"] })).toBeNull();
    expect(tidyOrders({ inbox: Array.from({ length: ORDER_MAX + 1 }, (_, i) => `t${i}`) })).toBeNull();
  });
  it("a drop in Threads keeps her order in the engine's settings, every device gets it, and the usual order comes back", async () => {
    const a = await fresh();
    a.setNav("threads");
    flushSync();
    expect(a.has("list-order")).toBe(true);
    const items = grouped(a).threads;
    const zones = grouped(a).zones("threads", items);
    // The last row of the first project's own (loose) rows goes to its zone's top.
    const zi = zones.findIndex((z) => z !== null && z !== "pin" && z !== "arch");
    const z = zones[zi]!;
    const ids = items.flatMap((x, i) => (x.t === "row" && zones[i] === z ? [x.id] : []));
    expect(ids.length).toBeGreaterThan(1);
    const last = ids[ids.length - 1];
    expect(await land(a, "threads", items, last, z, { zone: z, at: 0, before: ids[0], after: null })).toBe(true);
    flushSync();
    const kept = a.settings?.listOrders?.threads ?? [];
    expect(kept.indexOf(last)).toBe(kept.indexOf(ids[0]) - 1);
    const now = grouped(a).threads;
    const zn = grouped(a).zones("threads", now);
    expect(now.flatMap((x, i) => (x.t === "row" && zn[i] === z ? [x.id] : []))).toEqual([last, ...ids.slice(0, -1)]);
    expect(a.listOrder()).toEqual(rowsOf(now));
    // Another device connected to the same engine reads the same order.
    const r = await a.engine.call("settings.get", {});
    expect(r.settings.listOrders?.threads).toEqual(kept);
    // Alt+Down moves the chosen row one place down in its zone.
    a.select(last);
    expect(keyMove(a, now, 1)).toBe(true);
    await new Promise((r) => setTimeout(r, 0));
    flushSync();
    const k = grouped(a).threads;
    const zk = grouped(a).zones("threads", k);
    expect(k.flatMap((x, i) => (x.t === "row" && zk[i] === z ? [x.id] : [])).slice(0, 2)).toEqual([ids[0], last]);
    expect(keyMove(a, k, -1)).toBe(true);
    await new Promise((r) => setTimeout(r, 0));
    // Back to the usual order.
    await setHerOrder(a, "threads", null);
    flushSync();
    expect(herOrder(a, "threads")).toBeUndefined();
    expect(rowsOf(grouped(a).threads)).toEqual(rowsOf(items));
    a.dispose();
  });
  it("a drop into Pinned pins the thread, where she dropped it", async () => {
    const a = await fresh();
    a.setNav("threads");
    flushSync();
    const items = grouped(a).threads;
    const zones = grouped(a).zones("threads", items);
    const pi = zones.indexOf("pin");
    const ri = zones.findIndex((z) => z !== null && z !== "pin" && z !== "arch");
    expect(pi).toBeGreaterThanOrEqual(0);
    const id = items[ri].id;
    expect(await land(a, "threads", items, id, zones[ri]!, { zone: "pin", at: pi, before: items[pi].id, after: null })).toBe(true);
    await new Promise((r) => setTimeout(r, 20));
    flushSync();
    expect(a.shells.get(id)?.pinned).toBe(true);
    const now = grouped(a).threads;
    expect(now.find((x) => x.t === "row" && grouped(a).zones("threads", now)[now.indexOf(x)] === "pin")?.id).toBe(id);
    a.dispose();
  });
  it("the Inbox by project mixes pinned threads in: a pinned row doesn't wall its group in two", async () => {
    const a = await fresh();
    setGrouping("inbox", { by: "project" });
    flushSync();
    const items = grouped(a).inbox;
    const zones = grouped(a).zones("inbox", items);
    for (let i = 0; i < items.length; i++) if (items[i].t === "row") expect(zones[i]).not.toMatch(/pin$/);
    setGrouping("inbox", { by: "state" });
    a.dispose();
  });
  it("with an engine that doesn't keep it, the order is kept on the device", async () => {
    const a = new App(new MockEngine(world("demo"), { still: true, features: ROUND2.filter((f) => f !== "list-order") }));
    a.layout = "computer";
    await a.connect();
    await new Promise((r) => setTimeout(r, 30));
    expect(a.has("list-order")).toBe(false);
    const items = grouped(a).inbox;
    const rows = rowsOf(items);
    await setHerOrder(a, "inbox", [rows[rows.length - 1]]);
    expect(herOrder(a, "inbox")).toEqual([rows[rows.length - 1]]);
    expect(a.settings?.listOrders).toBeUndefined();
    await setHerOrder(a, "inbox", null);
    expect(herOrder(a, "inbox")).toBeUndefined();
    a.dispose();
  });
  it("the Group key's menu and the phone's sheet have the way back; the drag's look is tokens, its motion the tokens' ease", () => {
    expect(read("inbox/GroupKey.svelte")).toMatch(/setHerOrder\(app, place, null\)/);
    expect(read("inbox/GroupSheet.svelte")).toMatch(/setHerOrder\(app, place, null\)/);
    const css = read("inbox/grouping.css");
    expect(css).toMatch(/\.r27ghost \.ir,\s*\.r27ghost \.pr,[^{]*\.r27ghost \.pr\.r14 \{\s*background: var\(--color-raise\);/);
    expect(css).toMatch(/prefers-reduced-motion: reduce/);
    expect(css).toMatch(/data-effects='off'\] \.vl\.r27drag/);
    for (const f of ["inbox/order.ts", "inbox/order.svelte.ts", "inbox/drag.ts"]) expect(read(f), f).not.toMatch(/#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(/);
  });
});
