// Round 26 (lane inbox, Sam's 31 and 8; docs/reports/R26-INBOX.md): the Inbox as one list grouped by state (the
// groups' order, Done's fold, the counts, the keys between groups, pinned threads in their own state's group), which
// computer a project is on in the pickers, which rows carry a computer's mark, and no colour of its own in any file
// the lane added or changed (docs/THEMES.md).
import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { flushSync } from "svelte";
import { DONE_FOLD, groupFirst, groupJump, groupOf, groupOrder, inboxGroups, isWorking, split } from "../src/lib/inbox/groups";
import { awayMachine, byComputer, machineIcon } from "../src/lib/inbox/computers";
import { App } from "../src/lib/state/app.svelte";
import { MockEngine } from "../src/lib/engine/mock/MockEngine";
import { world } from "../src/lib/engine/mock/sets";
import type { Machine, Project, ThreadShell } from "../src/lib/protocol/types";

const W = new Set(["w1", "w2"]);
const working = (id: string) => W.has(id);
const shown = (xs: ReturnType<typeof inboxGroups>) =>
  xs.map((x) => (x.t === "row" ? x.id : x.t === "grp" ? `[${x.g} ${x.n}${x.g === "done" ? (x.open ? " open" : " shut") : ""}]` : "(clear)"));

describe("31: one list grouped by state", () => {
  const l = { need: ["n1", "n2"], changed: ["c1", "w1", "c2", "w2"], done: ["d1", "d2", "d3"] };
  it("Needs you, then Working, then Changed, then Done folded at the end, each with its count", () => {
    expect(shown(inboxGroups(l, working, () => false, false))).toEqual(["[need 2]", "n1", "n2", "[working 2]", "w1", "w2", "[changed 2]", "c1", "c2", "[done 3 shut]"]);
  });
  it("Done opened shows its rows, and J and K walk them after the rest", () => {
    expect(shown(inboxGroups(l, working, () => false, true)).slice(-4)).toEqual(["[done 3 open]", "d1", "d2", "d3"]);
    expect(groupOrder(l, working, () => false, false)).toEqual(["n1", "n2", "w1", "w2", "c1", "c2"]);
    expect(groupOrder(l, working, () => false, true)).toEqual(["n1", "n2", "w1", "w2", "c1", "c2", "d1", "d2", "d3"]);
  });
  it("nothing needs her: one quiet line at the top, not a group; empty groups are left out", () => {
    expect(shown(inboxGroups({ need: [], changed: ["c1"], done: [] }, working, () => false, false))).toEqual(["(clear)", "[changed 1]", "c1"]);
    expect(shown(inboxGroups({ need: [], changed: [], done: [] }, working, () => false, false))).toEqual(["(clear)"]);
    expect(shown(inboxGroups({ need: [], changed: ["w1"], done: ["d1"] }, working, () => false, false))).toEqual(["(clear)", "[working 1]", "w1", "[done 1 shut]"]);
  });
  it("pinned threads stay in their state's group, first in it; there is no Pinned group", () => {
    const pinned = (id: string) => id === "c2" || id === "n2";
    const xs = inboxGroups(l, working, pinned, false);
    expect(shown(xs)).toEqual(["[need 2]", "n2", "n1", "[working 2]", "w1", "w2", "[changed 2]", "c2", "c1", "[done 3 shut]"]);
    expect(xs.some((x) => x.t === "grp" && (x.g as string) === "pinned")).toBe(false);
    expect(split(l, working, pinned).changed).toEqual(["c2", "c1"]);
  });
  it("the left and right arrows go between the groups", () => {
    const xs = inboxGroups(l, working, () => false, true);
    expect(groupJump(xs, "n2", 1)).toBe("w1");
    expect(groupJump(xs, "w1", 1)).toBe("c1");
    expect(groupJump(xs, "c2", 1)).toBe("d1");
    expect(groupJump(xs, "d2", 1)).toBeNull();
    // Back: first to the start of its own group, then to the group before.
    expect(groupJump(xs, "c2", -1)).toBe("c1");
    expect(groupJump(xs, "c1", -1)).toBe("w1");
    expect(groupJump(xs, "n1", -1)).toBeNull();
    expect(groupJump(xs, null, 1)).toBe("n1");
    expect(groupFirst(xs, "changed")).toBe("c1");
    expect(groupFirst(inboxGroups(l, working, () => false, false), "done")).toBeNull();
  });
  it("a thread's group: Working is a changed thread whose agent or helpers still work", () => {
    const sh = (x: Partial<ThreadShell>) => ({ run: "idle", attention: { kind: "finished", at: 1 }, ...x }) as ThreadShell;
    expect(groupOf(sh({ attention: { kind: "request", at: 1 } }))).toBe("need");
    expect(groupOf(sh({ run: "working", attention: { kind: "working", at: 1 } }))).toBe("working");
    // R25-WAKE: its turn ended, its helpers still work.
    expect(groupOf(sh({ attention: { kind: "working", at: 1 } }))).toBe("working");
    expect(isWorking(sh({}))).toBe(false);
    expect(groupOf(sh({}))).toBe("changed");
    expect(groupOf(sh({ done: true }))).toBe("done");
    expect(groupOf(sh({ snoozedUntil: 9 }))).toBeNull();
  });
});

describe("31: the app walks and jumps the grouped list", () => {
  it("J and K walk the groups' order, a tab's key shows its group, and Done opens from it", async () => {
    const a = new App(new MockEngine(world("demo"), { still: true }));
    a.layout = "computer";
    await a.connect();
    await new Promise((r) => setTimeout(r, 30));
    const o = a.listOrder();
    const gs = o.map((id) => groupOf(a.shells.get(id)));
    // The groups never go back: need before working before changed, and no done row while Done is folded.
    const rank = { need: 0, working: 1, changed: 2, done: 3 } as const;
    for (let i = 1; i < gs.length; i++) expect(rank[gs[i]!]).toBeGreaterThanOrEqual(rank[gs[i - 1]!]);
    expect(gs).not.toContain("done");
    a.setTab("changed");
    expect(groupOf(a.shells.get(a.sel!))).toBe("changed");
    expect(a.tab).toBe("need");
    a.setTab("done");
    flushSync();
    expect(a.flipped.has(DONE_FOLD)).toBe(true);
    expect(groupOf(a.shells.get(a.sel!))).toBe("done");
    expect(a.listOrder().length).toBe(o.length + a.done.length);
    a.dispose();
  });
});

describe("8: which computer a project is on", () => {
  const m = (id: string, self = false, online = true, os: Machine["os"] = "mac"): Machine => ({ id, name: id, os, online, self });
  const p = (id: string, machineId: string) => ({ id, name: id, machineId }) as Project;
  const machines = [m("far", false, false, "linux"), m("here", true)];
  it("groups projects under each computer, this one first; a project on two computers shows under both", () => {
    const shells = [{ id: "t", projectId: "a", machineId: "far" }] as ThreadShell[];
    const g = byComputer([p("a", "here"), p("b", "far"), p("c", "gone")], machines, shells);
    expect(g.map((x) => [x.machine?.id ?? null, x.projects.map((y) => y.id)])).toEqual([
      ["here", ["a"]],
      ["far", ["a", "b"]],
      [null, ["c"]],
    ]);
  });
  it("a row carries a computer's mark only for a thread on another computer, and only with more than one", () => {
    expect(awayMachine(machines, machines[0])?.id).toBe("far");
    expect(awayMachine(machines, machines[1])).toBeUndefined();
    expect(awayMachine([machines[0]], machines[0])).toBeUndefined();
    expect([machineIcon(machines[0]), machineIcon(machines[1]), machineIcon(m("x", false, true, "windows"))]).toEqual(["server", "monitor", "laptop"]);
  });
});

const ROOT = path.join(__dirname, "../src/lib");
const FILES = [
  "inbox/groups.ts",
  "inbox/groups.css",
  "inbox/computers.ts",
  "inbox/GroupHead.svelte",
  "words-r26-inbox.ts",
  "screens/ListColumn.svelte",
  "screens/InboxRow.svelte",
  "screens/RowLine.svelte",
  "phone/PList.svelte",
  "phone/PRow.svelte",
  "places/FilterRow.svelte",
  "places/ProjectPicker.svelte",
  "places/ProjectsMenu.svelte",
  "places/SheetProjects.svelte",
];
const NAMED = "white|black|red|green|blue|yellow|orange|purple|gray|grey|silver|navy|teal|maroon|olive|lime|aqua|fuchsia|pink|brown|gold";
const LITERALS = [
  /#[0-9a-fA-F]{3,8}\b(?![\w-])/,
  /\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(/,
  new RegExp(`(?:color|background(?:-color)?|border(?:-[a-z]+)?|fill|stroke|outline(?:-color)?)\\s*:\\s*[^;]*\\b(?:${NAMED})\\b`, "i"),
];
const strip = (s: string) =>
  s
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/(^|[^:])\/\/.*$/gm, "$1");

describe("no colour literal and no icon of its own in the files this lane touched", () => {
  for (const f of FILES)
    it(f, () => {
      const src = fs.readFileSync(path.join(ROOT, f), "utf8");
      const bad = strip(src)
        .split("\n")
        .map((l, i) => [i + 1, l] as const)
        .filter(([, l]) => LITERALS.some((r) => r.test(l.replace(/var\(--[\w-]+\)/g, "var()"))));
      expect(bad.map(([n, l]) => `${f}:${n}: ${l.trim()}`)).toEqual([]);
      // Every icon through Icon, from the app's own pack.
      expect(strip(src)).not.toMatch(/<svg[\s>]/);
    });
  it("radii in the new stylesheet come from the radius tokens or are round", () => {
    const css = strip(fs.readFileSync(path.join(ROOT, "inbox/groups.css"), "utf8"));
    for (const x of css.matchAll(/border-radius:\s*([^;]+);/g)) expect(x[1]).toMatch(/^(var\(--radius-|50%)/);
  });
  it("every icon this lane names is in Lumen's tables", () => {
    const tables = ["ui/icons.ts", "ui/icons-more.ts"].map((f) => (fs.existsSync(path.join(ROOT, f)) ? fs.readFileSync(path.join(ROOT, f), "utf8") : "")).join("\n");
    for (const n of ["pin", "monitor", "server", "laptop", "chevron-down", "list-filter", "x", "check", "circle-check"]) expect(tables, n).toMatch(new RegExp(`['"]${n}['"]\\s*:`));
  });
});
