// Round 28 (lane folders; docs/reports/R28-FOLDERS.md): Sam's 105, her thread folders in the Inbox and Threads. The
// list model (a folder anywhere she put it, its threads drawn in it and out of their groups), the rules (as the
// engine's), the store against the MockEngine (made, renamed, an icon, put in, taken out, deleted with its threads
// kept), the drags' landings (a folder moved, a thread into, within and out of a folder), and the theme's defaults.
import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { flushSync } from "svelte";
import { fdOf, inFolders, keepsEntry, shownOrder, summary, withFolders } from "../src/lib/folders/model";
import { folderEntry, themeFoldersProblems, tidyFolders, withoutGone } from "../src/lib/folders/rules";
import { deleteFolder, foldersOf, lookOf, makeFolder, newName, putIn, renameFolder, setLook, setOpen, takeOut, themeFolders, withThreads } from "../src/lib/folders/store.svelte";
import { grouped } from "../src/lib/inbox/grouping.svelte";
import { rowsOf } from "../src/lib/inbox/grouping";
import { folderZone, moveChange, zonesOf } from "../src/lib/inbox/order";
import { folderSlots, land } from "../src/lib/inbox/drag";
import { herOrder } from "../src/lib/inbox/order.svelte";
import { App } from "../src/lib/state/app.svelte";
import { MockEngine } from "../src/lib/engine/mock/MockEngine";
import { world } from "../src/lib/engine/mock/sets";
import { checkTheme } from "../src/lib/theme/format";
import { BUILTIN, looks } from "../src/lib/theme/looks.svelte";

const lib = path.join(__dirname, "../src/lib");
const read = (f: string) => fs.readFileSync(path.join(lib, f), "utf8");
const F = (id: string, threads: string[], name = id) => ({ id, name, threads });
const shown = (xs: { t: string; id: string; f?: string; open?: boolean; n?: number }[]) => xs.map((x) => (x.t === "fd" ? `[${x.id.slice(3)} ${x.n}${x.open ? "" : " shut"}]` : x.t === "row" ? (x.f ? `${x.f}/${x.id}` : x.id) : x.t));

describe("105: the list with her folders", () => {
  const items = [
    { t: "grp", id: "g:need" },
    { t: "row", id: "a" },
    { t: "row", id: "b" },
    { t: "grp", id: "g:working" },
    { t: "row", id: "c" },
    { t: "row", id: "d" },
  ];
  const all = new Set(["a", "b", "c", "d", "x", "y", "z"]);
  const base = { shows: (id: string) => all.has(id), open: () => false, hideEmpty: false };
  it("a folder never placed sits at the top; one placed sits by the rows she put it between, in whatever group", () => {
    const folders = [F("f1", ["x", "y"]), F("f2", ["z"])];
    expect(shown(withFolders(items, { ...base, folders, order: undefined }))).toEqual(["[f1 2 shut]", "[f2 1 shut]", "grp", "a", "b", "grp", "c", "d"]);
    // Her order: a, f2, b, c, f1, d: f2 goes before b, f1 before d (in Working), not sorted to the top.
    const order = ["a", folderEntry("f2"), "b", "c", folderEntry("f1"), "d"];
    expect(shown(withFolders(items, { ...base, folders, order }))).toEqual(["grp", "a", "[f2 1 shut]", "b", "grp", "c", "[f1 2 shut]", "d"]);
    // Placed after every row: after the last one she placed before it.
    expect(shown(withFolders(items, { ...base, folders: [F("f1", ["x"])], order: ["a", "b", "c", "d", folderEntry("f1")] }))).toEqual(["grp", "a", "b", "grp", "c", "d", "[f1 1 shut]"]);
    // Placed before every row (her order starts with it): at the top, over the first group's head, as when never placed.
    expect(shown(withFolders(items, { ...base, folders: [F("f1", ["x"])], order: [folderEntry("f1"), "a", "b"] }))).toEqual(["[f1 1 shut]", "grp", "a", "b", "grp", "c", "d"]);
  });
  it("an open folder's threads follow it in her order inside it; a filter leaves out a folder with none shown", () => {
    const folders = [F("f1", ["y", "x", "gone"]), F("f2", ["off"])];
    const out = withFolders(items, { ...base, folders, order: undefined, open: (f) => f === "f1", hideEmpty: true });
    expect(shown(out)).toEqual(["[f1 2]", "f1/y", "f1/x", "grp", "a", "b", "grp", "c", "d"]);
    expect(out.map(fdOf).filter(Boolean)).toEqual(["f1"]);
  });
  it("a thread in a folder the list shows is drawn there only; what the list shows, as her order holds it", () => {
    expect([...inFolders({ folders: [F("f1", ["a", "nope"])], shows: base.shows })]).toEqual(["a"]);
    const out = withFolders(items.filter((x) => x.id !== "a"), { ...base, folders: [F("f1", ["a"])], order: undefined, open: () => true });
    expect(rowsOf(out)).toEqual(["a", "b", "c", "d"]);
    expect(shownOrder(out)).toEqual([folderEntry("f1"), "b", "c", "d"]);
  });
  it("the Inbox's 'nothing needs you' line stays first, the folders after it", () => {
    const out = withFolders([{ t: "clear", id: "clear" }, { t: "row", id: "a" }], { ...base, folders: [F("f1", ["x"])], order: undefined });
    expect(shown(out)).toEqual(["clear", "[f1 1 shut]", "a"]);
  });
  it("a folder's line says the most pressing first, at most two things", () => {
    expect(summary(["run", "working", "done"])).toEqual([{ k: "run", n: 1 }, { k: "working", n: 1 }]);
    expect(summary(["failed", "review", "review"])).toEqual([{ k: "failed", n: 1 }, { k: "review", n: 2 }]);
    expect(summary(["done", "done"])).toEqual([{ k: "done", n: 2 }]);
    // Item 123: an agent that ended its turn has replied; that is news, a thread she put away is not.
    expect(summary(["replied", "done", "idle"])).toEqual([{ k: "replied", n: 1 }]);
    expect(summary([])).toEqual([{ k: "empty", n: 0 }]);
  });
});

describe("105: the rules, as the engine's", () => {
  it("checked, a thread in its first folder only, empty icons and pictures left out", () => {
    const t = tidyFolders([{ id: "a", name: " Launch ", threads: ["t1", "t2", "t1"], icon: "" }, { id: "b", name: "N", threads: ["t2", "t3"] }]);
    expect(t).toEqual([{ id: "a", name: "Launch", threads: ["t1", "t2"] }, { id: "b", name: "N", threads: ["t3"] }]);
    expect(typeof tidyFolders([{ id: "A b", name: "x", threads: [] }])).toBe("string");
    expect(typeof tidyFolders([{ id: "a", name: "", threads: [] }])).toBe("string");
    expect(typeof tidyFolders([{ id: "a", name: "x", threads: [], picture: "https://x/a.png" }])).toBe("string");
    expect(typeof tidyFolders([{ id: "a", name: "x", threads: [], icon: "nope" }], (n) => n === "star")).toBe("string");
  });
  it("a gone folder's entry leaves her order; her order keeps a folder she has and a thread the app knows", () => {
    expect(withoutGone(["t1", "folder_a", "folder_gone"], [F("a", [])])).toEqual(["t1", "folder_a"]);
    const keep = keepsEntry((x) => x === "t1", [F("a", [])]);
    expect(["t1", "t9", "folder_a", "folder_b"].filter(keep)).toEqual(["t1", "folder_a"]);
  });
  it("threads taken out of every folder, then put in one at a place", () => {
    const fs = [F("a", ["t1", "t2", "t3"]), F("b", ["t4"])];
    expect(withThreads(fs, ["t4"], "a", 1).map((f) => f.threads)).toEqual([["t1", "t4", "t2", "t3"], []]);
    expect(withThreads(fs, ["t1"], "a", 3)[0].threads).toEqual(["t2", "t3", "t1"]);
    expect(withThreads(fs, ["t2"], null)[0].threads).toEqual(["t1", "t3"]);
  });
  it("a zone for each folder's threads; into a folder from anywhere, out of one into the list", () => {
    const z = zonesOf([{ t: "gk", id: "g" }, { t: "fd", id: "fd:f1" }, { t: "row", id: "x", f: "f1" }, { t: "row", id: "a" }], (id, head) => `${head}/${id}`);
    expect(z).toEqual([null, null, folderZone("f1"), "g/a"]);
    const can = { pin: true, folders: true };
    expect(moveChange("g\nh\n", folderZone("f1"), undefined, can)).toEqual({ into: "f1" });
    expect(moveChange(folderZone("f1"), "g\nh\n", undefined, can)).toEqual({ into: null });
    expect(moveChange(folderZone("f1"), folderZone("f1"), undefined, can)).toEqual({});
    expect(moveChange(folderZone("f1"), "arch", undefined, can)).toBeNull();
  });
  it("a folder's row may land before any row of the list or another folder, never among its own threads", () => {
    const items = [{ t: "fd", id: "fd:f1" }, { t: "row", id: "x", f: "f1" }, { t: "row", id: "a" }, { t: "fd", id: "fd:f2" }, { t: "row", id: "b" }];
    expect(folderSlots(items as never, "f1").map((s) => [s.at, s.before, s.after])).toEqual([
      [2, "a", null],
      [3, folderEntry("f2"), null],
      [4, "b", null],
      [5, null, "b"],
    ]);
  });
  it("a theme's folder defaults: an icon of Lumen's tables, a small picture, a name; each problem names its field", () => {
    const ok = (n: string) => n === "star";
    expect(themeFoldersProblems({ icon: "star", name: "Box" }, ok)).toEqual([]);
    expect(themeFoldersProblems({ icon: "x9", picture: "nope", name: " " }, ok).map((p) => p.split(" ")[0])).toEqual(["folders.icon", "folders.picture", "folders.name"]);
    const t = structuredClone(BUILTIN[0].theme);
    expect(checkTheme({ ...t, folders: { icon: "star", name: "Box" } })).toEqual([]);
    expect(checkTheme({ ...t, folders: { icon: "no-such" } }).some((p) => p.startsWith("folders.icon"))).toBe(true);
  });
});

const fresh = async () => {
  const a = new App(new MockEngine(world("demo"), { still: true }));
  a.layout = "computer";
  await a.connect();
  await new Promise((r) => setTimeout(r, 30));
  return a;
};

describe("105: her folders against the engine", () => {
  it("made with threads, renamed, an icon, put in, taken out, deleted: the threads are hers all along", async () => {
    const a = await fresh();
    a.setNav("threads");
    flushSync();
    expect(a.has("thread-folders")).toBe(true);
    const before = rowsOf(grouped(a).threads);
    const [t1, t2, t3] = before;
    const id = (await makeFolder(a, [t1, t2], "Launch", { open: true }))!;
    flushSync();
    expect(foldersOf(a)).toEqual([{ id, name: "Launch", threads: [t1, t2] }]);
    // The engine keeps them: another device reads the same.
    expect((await a.engine.call("settings.get", {})).settings.threadFolders).toEqual(foldersOf(a));
    // Open, its threads follow it; out of their project's group; J and K walk the list as drawn.
    let items = grouped(a).threads;
    const at = items.findIndex((x) => fdOf(x) === id);
    expect(at).toBeGreaterThanOrEqual(0);
    expect(shown(items.slice(at, at + 3))).toEqual([`[${id} 2]`, `${id}/${t1}`, `${id}/${t2}`]);
    expect(items.filter((x) => x.t === "row" && (x.id === t1 || x.id === t2)).length).toBe(2);
    expect(a.listOrder()).toEqual(rowsOf(items));
    // Closed: its threads aren't drawn; the count stays.
    setOpen(id, false);
    flushSync();
    items = grouped(a).threads;
    expect(rowsOf(items)).not.toContain(t1);
    expect(items.find((x) => fdOf(x) === id)).toMatchObject({ n: 2, open: false });
    expect(await renameFolder(a, id, "Certael launch")).toBe(true);
    expect(await setLook(a, id, { icon: "star" })).toBe(true);
    expect(await putIn(a, id, [t3], 0)).toBe(true);
    expect(foldersOf(a)[0]).toMatchObject({ name: "Certael launch", icon: "star", threads: [t3, t1, t2] });
    expect(await takeOut(a, [t1])).toBe(true);
    expect(foldersOf(a)[0].threads).toEqual([t3, t2]);
    // A wrong icon is refused and nothing changes.
    expect(await setLook(a, id, { icon: "no-such-icon" })).toBe(false);
    expect(foldersOf(a)[0].icon).toBe("star");
    // Deleted: the folder goes, its threads are back in the list, none deleted; Undo brings it back.
    await deleteFolder(a, id);
    flushSync();
    expect(foldersOf(a)).toEqual([]);
    expect([...rowsOf(grouped(a).threads)].sort()).toEqual([...before].sort());
    expect(a.toast?.undo).toBeTypeOf("function");
    await a.toast!.undo!();
    flushSync();
    expect(foldersOf(a)[0]).toMatchObject({ id, threads: [t3, t2] });
    a.dispose();
  });
  it("in the Inbox: a folder's thread leaves its group, and a folder that needs her keeps away 'nothing needs you'", async () => {
    const a = await fresh();
    flushSync();
    const need = a.need.slice(0, 1);
    expect(need.length).toBe(1);
    const id = (await makeFolder(a, need, "Asks"))!;
    flushSync();
    const items = grouped(a).inbox;
    expect(rowsOf(items)).not.toContain(need[0]);
    expect(items.find((x) => fdOf(x) === id)).toMatchObject({ n: 1 });
    if (a.need.length === 1) expect(items.some((x) => x.t === "clear")).toBe(false);
    a.dispose();
  });
  it("dragging: a folder's row to another place, a thread into an open folder at a place, and out again", async () => {
    const a = await fresh();
    a.setNav("threads");
    flushSync();
    const [t1, t2, t3] = rowsOf(grouped(a).threads);
    const id = (await makeFolder(a, [t1], "One", { open: true }))!;
    flushSync();
    let items = grouped(a).threads;
    // The folder's row after t3.
    const slots = folderSlots(items, id);
    const s3 = slots.find((s) => s.before === t3)!;
    expect(await land(a, "threads", items, "fd:" + id, "fdrow", { ...s3, before: null, after: t3 })).toBe(true);
    flushSync();
    const o = herOrder(a, "threads")!;
    expect(o.indexOf(folderEntry(id))).toBe(o.indexOf(t3) + 1);
    // t2 into the folder, before t1.
    items = grouped(a).threads;
    const zones = grouped(a).zones("threads", items);
    const from = zones[items.findIndex((x) => x.t === "row" && x.id === t2)]!;
    expect(await land(a, "threads", items, t2, from, { zone: folderZone(id), at: 0, before: t1, after: null })).toBe(true);
    expect(foldersOf(a)[0].threads).toEqual([t2, t1]);
    // And out again, into the list.
    flushSync();
    items = grouped(a).threads;
    const z2 = grouped(a).zones("threads", items);
    const to = z2.find((z) => z !== null && !z.startsWith("fd\n") && z !== "pin" && z !== "arch")!;
    expect(await land(a, "threads", items, t2, folderZone(id), { zone: to, at: 0, before: null, after: null })).toBe(true);
    expect(foldersOf(a)[0].threads).toEqual([t1]);
    a.dispose();
  });
});

describe("105: the look follows the theme", () => {
  it("a folder with no icon of its own wears the theme's, and a new folder takes the theme's name; Next's: the folder", async () => {
    themeFolders();
    await new Promise((r) => setTimeout(r, 50));
    expect(lookOf({})).toEqual({ icon: "folder" });
    expect(lookOf({}, true)).toEqual({ icon: "folder-open" });
    expect(newName()).toBe("New folder");
    const was = looks.themes;
    const k = structuredClone(BUILTIN[0]);
    k.theme.folders = { icon: "star", name: "Box" };
    looks.themes = [k, ...was.slice(1)];
    expect(lookOf({})).toEqual({ icon: "star" });
    expect(lookOf({ icon: "bookmark" })).toEqual({ icon: "bookmark" });
    expect(lookOf({ picture: "data:image/png;base64,AAAA" })).toMatchObject({ picture: "data:image/png;base64,AAAA" });
    expect(newName()).toBe("Box");
    looks.themes = was;
  });
  it("the folders' styles use theme tokens only and the motion tokens' ease, with reduced motion and Effects off", () => {
    const css = read("folders/folders.css");
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/i);
    expect(css).toContain("var(--ease-out)");
    expect(css).toContain("prefers-reduced-motion");
    expect(css).toContain(":root[data-effects='off']");
  });
});
