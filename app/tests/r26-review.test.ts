// Round 26 (lane review, Sam's 57; docs/reports/R26-REVIEW.md): a long line in the review scrolls sideways. The width
// a file's lines scroll to (advances of the mono font: tabs to their stop, wide characters two), and the rules that
// make it so: one scroller a file, the numbers and the sign held at the left on their line's ground, a hunk's head, a
// comment and Show more the width of the view, and no colour of the lane's own (docs/THEMES.md).
import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { cols, longest, TAB, wide } from "../src/lib/review/width";

const read = (p: string) => fs.readFileSync(path.join(__dirname, "../src/lib", p), "utf8");
/** The lane's own block of a CSS file: from its round 26 head to the end. */
const block = (css: string) => css.slice(css.indexOf("Round 26"));

describe("57: the width of a file's code", () => {
  it("counts one advance a character", () => {
    expect(cols("")).toBe(0);
    expect(cols("const a = 1;")).toBe(12);
    expect(cols("x".repeat(300))).toBe(300);
  });
  it("runs a tab to the next stop of the browser's tab size", () => {
    expect(TAB).toBe(8);
    expect(cols("\t")).toBe(8);
    expect(cols("ab\tc")).toBe(9);
    expect(cols("\t\tx")).toBe(17);
    expect(cols("1234567\tx")).toBe(9);
    expect(cols("12345678\tx")).toBe(17);
  });
  it("counts a wide character two and a joining mark none", () => {
    expect(wide("中".codePointAt(0)!)).toBe(true);
    expect(wide("a".codePointAt(0)!)).toBe(false);
    expect(cols("中文")).toBe(4);
    expect(cols("한글")).toBe(4);
    expect(cols("😀")).toBe(2);
    expect(cols("é")).toBe(1);
    expect(cols("👍\u{FE0F}")).toBe(2);
  });
  it("takes the longest code line, never a hunk's head", () => {
    const lines = [
      { kind: "hunk" as const, text: "@@ -1,3 +1,4 @@ " + "h".repeat(500) },
      { kind: "context" as const, text: "short" },
      { kind: "del" as const, text: "\tx".repeat(20) },
      { kind: "add" as const, text: "y".repeat(120) },
    ];
    expect(longest(lines)).toBe(161);
    expect(longest([])).toBe(0);
    expect(longest(lines.slice(0, 2))).toBe(5);
  });
});

describe("57: the rules", () => {
  const svelte = read("screens/DiffFile.svelte");
  const css = block(read("screens/review.css"));
  const git = block(read("screens/git/git.css"));
  it("one column's lines sit in one sideways scroller, sized by the longest line, Split left as it was", () => {
    expect(svelte).toMatch(/longest\(f\.lines\)/);
    expect(svelte).toMatch(/<div class="dx" style:--dcols=\{wcols\}>/);
    expect(svelte).toMatch(/<div class="dxw" aria-hidden="true"><\/div><VList/);
    expect(svelte).toMatch(/\{#if split\}\s*<VList/);
    expect(css).toMatch(/\.dx \{[^}]*overflow-x: auto;[^}]*overscroll-behavior-x: contain;[^}]*container-type: inline-size;/);
    expect(css).toMatch(/\.dxw \{[^}]*font: 12px\/0 var\(--font-mono\);[^}]*width: calc\(var\(--dxgut\) \+ var\(--dcols, 0\) \* 1ch \+ 12px\);/);
    expect(css).toMatch(/\.dxi \{[^}]*width: max-content;[^}]*min-width: 100%;/);
  });
  it("the code is no longer cut, a hunk's head still is", () => {
    expect(css).toMatch(/\.dx \.ln:not\(\.hunk\) code \{[^}]*overflow: visible;[^}]*text-overflow: clip;/);
  });
  it("the numbers and the sign stay at the left, on their line's ground", () => {
    expect(css).toMatch(/\.dx \.ln:not\(\.hunk\) > :nth-child\(-n \+ 3\) \{[^}]*position: sticky;[^}]*background: var\(--dxbg\);/);
    expect(css).toMatch(/:nth-child\(2\) \{\s*left: var\(--c1\);/);
    expect(css).toMatch(/:nth-child\(3\) \{\s*left: calc\(var\(--c1\) \+ var\(--c2\)\);/);
    expect(css).toMatch(/\.dx \.ln\.add > :nth-child\(-n \+ 3\) \{\s*background: linear-gradient\(var\(--color-dadd\), var\(--color-dadd\)\), var\(--dxbg\);/);
    expect(css).toMatch(/\.dx \.ln\.del > :nth-child\(-n \+ 3\) \{\s*background: linear-gradient\(var\(--color-ddel\), var\(--color-ddel\)\), var\(--dxbg\);/);
    // A phone's one gutter: the new number, or the old one on a removed line (phone.css's 0 and 58 px).
    expect(css).toMatch(/\.ph \.dx \.ln \{\s*--c1: 0px;\s*--c2: 58px;/);
    expect(css).toMatch(/\.ph \.dx \.ln\.del \{\s*--c1: 58px;\s*--c2: 0px;/);
  });
  it("a hunk's head, a comment and Show more stay the width of the view", () => {
    expect(css).toMatch(/\.dx \.dxs \{[^}]*position: sticky;[^}]*left: 0;[^}]*width: 100cqw;/);
    expect(svelte).toMatch(/<div class="dxs"><div class="ln hunk"/);
    expect(svelte).toMatch(/\{:else if r\.k === 'c'\}\s*<div class="dxs">/);
    expect(svelte).toMatch(/<div class="nolines dxs">/);
  });
  it("the Git view's diff, the same rule, scrolls the same way", () => {
    expect(git).toMatch(/\.gdl \{[^}]*display: grid;[^}]*overflow-x: auto;[^}]*container-type: inline-size;/);
    expect(git).toMatch(/\.gdl > \.ln:not\(\.hunk\) \{\s*min-width: max-content;/);
    expect(git).toMatch(/\.gdl > \.ln:not\(\.hunk\) > :nth-child\(-n \+ 3\) \{[^}]*position: sticky;/);
  });
  it("no colour of its own: tokens only", () => {
    for (const c of [css, git, read("review/width.ts")]) expect(c).not.toMatch(/#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(|\b(white|black|grey|gray)\b/i);
    for (const v of (css + git).match(/var\(--[a-z0-9-]+/g) ?? []) expect(v).toMatch(/var\(--(color-|font-mono|dx|dcols|c1|c2|gm|inset-right$)/);
  });
});
