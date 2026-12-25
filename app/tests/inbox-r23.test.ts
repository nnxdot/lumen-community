// Round 23 (lane inbox, Sam's picks 1, 3, 4, 6, 9, 10, 12 of the Inbox polish drawing): the rows' words (finished rows
// quiet, a working row's step in words), the Pinned group's order, and no colour of its own in any file the lane
// added or changed: only the theme's tokens (docs/THEMES.md; Sam: "make sure all these are picked up by themes").
import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { rowLabel } from "../src/lib/words";
import { QUIET_KINDS, stepNow } from "../src/lib/words-inbox";
import { inboxItems, pinFirst } from "../src/lib/inbox/pinned";
import { mockTitle } from "../src/lib/engine/mock/MockEngine";

describe("1: finished rows go quiet", () => {
  it("finished and done lose their word; every state that needs her or is going keeps it", () => {
    expect([...QUIET_KINDS].sort()).toEqual(["done", "finished"]);
    for (const k of [
      "request",
      "question",
      "failure",
      "review",
      "running",
      "working",
      "stopped",
      "waiting",
    ])
      expect(QUIET_KINDS.has(k)).toBe(false);
    expect(
      rowLabel("finished", { detail: "Here is Lumen as a small galaxy." }),
    ).toMatchObject({
      kind: "finished",
      rest: "Here is Lumen as a small galaxy.",
    });
  });
});

describe("10: a working row says what the agent does", () => {
  it("in words, from the step the engine says runs, with how long", () => {
    expect(
      rowLabel("working", {
        detail: "src/renderer.ts",
        step: "edit",
        elapsed: "40s",
      }),
    ).toMatchObject({
      word: "Editing",
      rest: "renderer.ts",
      after: "40s",
      mono: false,
    });
    expect(
      rowLabel("working", {
        detail: "./gradlew :shared:desktopTest --tests PagedListTest",
        step: "run",
        elapsed: "3m 02s",
      }),
    ).toMatchObject({ word: "Running tests", mono: true, after: "3m 02s" });
    expect(
      rowLabel("working", { detail: "npm run build", step: "run" }),
    ).toMatchObject({ word: "Running", rest: "npm run build" });
    expect(stepNow("fetch", "https://docs.example.org/a/b")).toMatchObject({
      word: "Fetching",
      rest: "docs.example.org",
    });
    for (const c of [
      "cargo test -p lumen-engine",
      "npx vitest run tests/x.test.ts",
      "python3 -m unittest test_lumen_relay",
      "pytest -q",
      "go test ./...",
    ])
      expect(stepNow("run", c).word).toBe("Running tests");
    for (const c of ["npm run dev", "git status", "ls -la"])
      expect(stepNow("run", c).word).toBe("Running");
  });
  it("an older engine (no step) keeps its words", () => {
    expect(rowLabel("working", { detail: "npm test" })).toMatchObject({
      kind: "running",
      word: "Running",
      rest: "npm test",
      mono: true,
    });
    expect(rowLabel("working", { elapsed: "12s" })).toMatchObject({
      kind: "working",
      rest: "12s",
    });
  });
});

describe("12: pinned threads on top", () => {
  const pinned = (id: string) => id.startsWith("p");
  const w = { pinned: "Pinned", changed: "Changed" };
  it("a Pinned group above what needs her and Changed, from either", () => {
    const items = inboxItems(
      "need",
      ["n1", "p-need"],
      ["c1", "p-ch", "c2"],
      2,
      pinned,
      w,
    );
    expect(
      items.map((x) =>
        x.t === "row" ? x.id : x.t === "gh" ? `[${x.label}]` : "(clear)",
      ),
    ).toEqual(["[Pinned]", "p-need", "p-ch", "n1", "[Changed]", "c1", "c2"]);
    // J and K walk the same order.
    expect(pinFirst(["n1", "p-need", "c1", "p-ch", "c2"], pinned)).toEqual([
      "p-need",
      "p-ch",
      "n1",
      "c1",
      "c2",
    ]);
  });
  it("nothing pinned: the list as before", () => {
    const items = inboxItems("need", [], ["c1", "c2"], 0, () => false, w);
    expect(items.map((x) => x.t)).toEqual(["clear", "gh", "row", "row"]);
    expect(
      inboxItems("changed", [], ["c1", "p2"], 0, pinned, w).map((x) =>
        x.t === "row" ? x.id : x.t,
      ),
    ).toEqual(["gh", "p2", "c1"]);
  });
});

describe("6: the stand-in namer", () => {
  it("names as the drawing shows", () => {
    expect(mockTitle("can u make opus 5.5 say hi")).toBe(
      "Make opus 5.5 say hi",
    );
    expect(mockTitle("is this app safe? just tell me what u think")).toBe(
      "Is this app safe? just tell",
    );
  });
});

const ROOT = path.join(__dirname, "../src/lib");
const FILES = [
  "inbox/inbox-r23.css",
  "inbox/density.svelte.ts",
  "inbox/pinned.ts",
  "words-inbox.ts",
  "screens/InboxRow.svelte",
  "screens/RowLine.svelte",
  "screens/ListColumn.svelte",
  "phone/PRow.svelte",
  "phone/PList.svelte",
  "phone/gesture.ts",
  "places/FilterRow.svelte",
  "screens/settings/Threads.svelte",
];
const NAMED =
  "white|black|red|green|blue|yellow|orange|purple|gray|grey|silver|navy|teal|maroon|olive|lime|aqua|fuchsia|pink|brown|gold";
const LITERALS = [
  /#[0-9a-fA-F]{3,8}\b(?![\w-])/,
  /\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(/,
  new RegExp(
    `(?:color|background(?:-color)?|border(?:-[a-z]+)?|fill|stroke|outline(?:-color)?)\\s*:\\s*[^;]*\\b(?:${NAMED})\\b`,
    "i",
  ),
];
const strip = (s: string) =>
  s
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/(^|[^:])\/\/.*$/gm, "$1");

describe("no colour literal in the files the Inbox polish touched", () => {
  for (const f of FILES)
    it(f, () => {
      const lines = strip(fs.readFileSync(path.join(ROOT, f), "utf8")).split(
        "\n",
      );
      // A token's name (var(--color-blue)) is not a named colour.
      const bad = lines
        .map((l, i) => [i + 1, l] as const)
        .filter(([, l]) =>
          LITERALS.some((r) => r.test(l.replace(/var\(--[\w-]+\)/g, "var()"))),
        );
      expect(bad.map(([n, l]) => `${f}:${n}: ${l.trim()}`)).toEqual([]);
    });
  it("radii in the new stylesheet come from the radius tokens", () => {
    const css = strip(
      fs.readFileSync(path.join(ROOT, "inbox/inbox-r23.css"), "utf8"),
    );
    for (const m of css.matchAll(/border-radius:\s*([^;]+);/g))
      expect(m[1]).toMatch(/^var\(--radius-/);
  });
});
