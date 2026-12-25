// Round 23, lane motion (the study's items 1 and 10; Next/docs/reports/R23-PERF-MOTION.md).
// 1. The working effects move by transform and opacity only, and never on an element that carries a mask: turning the
//    masked comet ring made Chromium resolve its mask again on every frame the page drew; the shimmer moved a
//    background, which the compositor can't move. 10. The idle preload is by layout and never fetches the visual
//    renderers. And the files this lane changed take their colours from the theme (THEMES.md).
import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const LIB = path.join(__dirname, '../src/lib');
const read = (f: string) => fs.readFileSync(path.join(LIB, f), 'utf8');
const comet = read('styles/comet.css');
const effects = read('styles/effects.css');

/** Every rule block (selector, body) of a stylesheet, at any depth (media queries' too). */
function rules(css: string): { sel: string; body: string }[] {
  const out: { sel: string; body: string }[] = [];
  const src = css.replace(/\/\*[\s\S]*?\*\//g, '');
  const re = /([^{}]+)\{([^{}]*)\}/g;
  for (const m of src.matchAll(re)) out.push({ sel: m[1].trim(), body: m[2] });
  return out;
}
const animated = (body: string) => /(^|[\s;])animation\s*:\s*(?!none)[\w-]+/.test(body);

describe('the working effects move on the compositor (item 1)', () => {
  it('every keyframe of the comet, the beam, the pulse, the line and the shimmer moves transform or opacity only', () => {
    const names: string[] = [];
    for (const css of [comet, effects])
      for (const m of css.matchAll(/@keyframes ([\w-]+) \{([\s\S]*?)\n\}/g)) {
        names.push(m[1]);
        const props = [...m[2].matchAll(/^\s+([\w-]+):/gm)].map((x) => x[1]);
        expect(props.length, m[1]).toBeGreaterThan(0);
        for (const p of props) expect(p === 'transform' || p === 'opacity', `${m[1]}: ${p}`).toBe(true);
      }
    expect(names).toEqual(expect.arrayContaining(['cm-turn', 'cm-out', 'seam-fall', 'bm-turn', 'bm-breathe', 'bm-slide', 'bm-shim', 'bm-shim-back']));
  });
  it('nothing that turns or slides carries a mask or a background-clip of its own', () => {
    for (const css of [comet, effects])
      for (const r of rules(css))
        if (animated(r.body) && !/cm-out/.test(r.body)) {
          expect(r.body, r.sel).not.toMatch(/(^|\s)(-webkit-)?mask(-image)?\s*:/);
          expect(r.body, r.sel).not.toMatch(/background-clip/);
        }
  });
  it('the comet turns the square inside its ring, and the ring with its mask holds still', () => {
    const ring = rules(comet).filter((r) => /^\.comet(\.run)?$/.test(r.sel));
    expect(ring.length).toBeGreaterThan(0);
    for (const r of ring) expect(animated(r.body), r.sel).toBe(false);
    expect(rules(comet).find((r) => r.sel === '.comet.run .cmf')?.body).toMatch(/animation: cm-turn 1\.2s linear infinite/);
    // Still where nothing moves: off screen, the page hidden, a pop-up over the app, Effects: Off, reduced motion.
    const still = rules(comet).find((r) => r.sel.includes('.comet.run.bm-idle .cmf'))!;
    for (const s of ['.comet.run.bm-idle .cmf', ':root[data-page-hidden] .comet.run .cmf', ':root[data-beam-covered] .comet.run .cmf', ':root[data-covered] .comet.run .cmf', ":root[data-effects='off'] .comet.run .cmf"]) expect(still.sel).toContain(s);
    expect(still.body).toMatch(/animation: none/);
    expect(comet).toMatch(/@media \(prefers-reduced-motion: reduce\) \{\s+\.comet\.run \.cmf \{\s+animation: none;/);
  });
  it('the shimmer is a window and the words\' copy moving by as much the other way: the same 2.2 s, the same 260% light', () => {
    const w = rules(effects).find((r) => r.sel === '.shw')!.body;
    const t = rules(effects).find((r) => r.sel === '.shm > .sht')!.body;
    expect(w).toMatch(/width: 260%/);
    expect(rules(effects).find((r) => r.sel === '.shm')!.body).toMatch(/mask: linear-gradient\(90deg, transparent 38%, #000 50%, transparent 62%\)/);
    expect(w).toMatch(/animation: bm-shim 2\.2s linear infinite/);
    expect(t).toMatch(/animation: bm-shim-back 2\.2s linear infinite/);
    expect(t).toMatch(/width: calc\(100% \/ 2\.6\)/);
    // The window travels 1.6 of the words' widths (1.6 / 2.6 of its own), the copy 1.6 of its own (the words' width).
    expect(effects).toMatch(/@keyframes bm-shim \{\s+from \{\s+transform: translateX\(calc\(-1\.6 \/ 2\.6 \* 100%\)\);/);
    expect(effects).toMatch(/@keyframes bm-shim-back \{\s+from \{\s+transform: translateX\(160%\);/);
    // Paused off screen, while the page is hidden and under a pop-up; nothing under reduced motion.
    expect(effects).toMatch(/\.shim\.bm-idle \.shq \*,\s+:root\[data-page-hidden\] \.shq \* \{\s+animation-play-state: paused;/);
    expect(read('screens/compose/compose.css')).toMatch(/:root\[data-covered\] \.shq \* \{\s+animation-play-state: paused !important;/);
    expect(effects).toMatch(/@media \(prefers-reduced-motion: reduce\) \{\s+\.bmr \*,\s+\.shq \* \{\s+animation: none !important;/);
  });
  it('the words are in the page once: the copy is drawn from an attribute, hidden from a screen reader, and only under Full', () => {
    const shim = read('ui/Shim.svelte');
    expect(shim).toMatch(/<span class="shq" aria-hidden="true"><span class="shw"><span class="shm"><span class="sht" data-t=\{text\}><\/span><\/span><\/span><\/span>/);
    expect(shim).toMatch(/const lit = \$derived\(effects\.now === 'full'\)/);
    expect(effects).toMatch(/\.sht::before \{\s+content: attr\(data-t\);/);
    for (const f of ['ui/StateLabel.svelte', 'screens/steps/HelperPanel.svelte']) expect(read(f)).toMatch(/<Shim text=/);
  });
  // Round 23 settings (lane fix): the copy's rules name it inside its window only. A bare .sht matched Settings' own
  // header (.shead .sht), which took the copy's absolute place and endless slide: the heading moved to the side,
  // jumped away and came back slowly (Sam, build 13).
  it("the copy's rules never reach Settings' header, whose words share the class name", () => {
    const sels = rules(effects).flatMap((r) => r.sel.split(',').map((x) => x.trim()));
    for (const x of sels) if (/(^|[\s>+~])\.sht\b/.test(x)) expect(x, x).toMatch(/\.shm > \.sht\b/);
    expect(read('screens/settings/SettingsDialog.svelte')).toMatch(/<div class="shead"[^>]*>\s*<div class="sht">/);
  });
});

describe('the idle preload (item 10)', () => {
  const lazy = read('state/lazy.svelte.ts');
  const body = lazy.slice(lazy.indexOf('export function preloadWhenIdle('), lazy.indexOf("if ('requestIdleCallback' in window)", lazy.indexOf('export function preloadWhenIdle(')));
  it('never fetches the visual renderers', () => {
    expect(body).not.toMatch(/parts\.svelte|warm\(/);
  });
  it('fetches the computer\'s panes on a computer only, and on a phone or a Fold only what opening a thread there needs', () => {
    const computer = body.slice(body.indexOf("if (layout === 'computer') {"), body.indexOf('return;'));
    for (const x of ['ReviewPane', 'MoreItems']) expect(computer).not.toContain(`${x}.get()`);
    for (const x of ['ThreadPane', 'CommandMenu', 'NewPane', 'HeadWork']) expect(computer).toContain(`${x}.get()`);
    const touch = body.slice(body.indexOf('return;'));
    for (const x of ['ReviewPane', 'CommandMenu', 'NewPane', 'HeadWork', 'MoreItems']) expect(touch).not.toContain(`${x}.get()`);
    for (const x of ['ThreadPane', 'PhoneThread']) expect(touch).toContain(`${x}.get()`);
  });
  it('loads a visual renderer when a block requests it on every layout', () => {
    expect(read('state/app.svelte.ts')).not.toMatch(/warmVisuals|markdown\/parts/);
    expect(read('markdown/parts.svelte.ts')).toContain('parts[n].want()');
    expect(read('markdown/Markdown.svelte')).toContain('ready(');
  });
});

// THEMES.md: no colour literal in what this lane wrote. A mask's colour is only its alpha (never seen), so mask
// declarations are left out; the pill's light (`color-mix(…, #fff)`) was there before this round and is kept as it was.
const NAMED = /\b(?:color|background|border(?:-[a-z]+)?|fill|stroke|outline)\s*:\s*[^;]*\b(?:white|black|red|green|blue|gray|grey|orange|yellow|purple|pink|silver|navy|teal)\b/i;
function literals(text: string): string[] {
  const out: string[] = [];
  const src = text.replace(/\/\*[\s\S]*?\*\//g, (c) => c.replace(/[^\n]/g, ' ')).replace(/(-webkit-)?mask\s*:[^;]*;/g, (c) => c.replace(/[^\n]/g, ' '));
  for (const [i, line] of src.split('\n').entries()) {
    const code = line.replace(/\/\/.*$/, '').replace(/var\(--[\w-]+[^)]*\)/g, 'var()');
    if (/color-mix\(in srgb, currentColor 40%, #fff\)/.test(code)) continue;
    if (/[:=(\s,]#[0-9a-fA-F]{3,8}\b/.test(code)) out.push(`${i + 1}: ${line.trim()}`);
    else if (/\b(?:rgba?|hsla?|oklch|lab|lch)\(/i.test(code)) out.push(`${i + 1}: ${line.trim()}`);
    else if (NAMED.test(code)) out.push(`${i + 1}: ${line.trim()}`);
  }
  return out;
}
describe('colours from the theme (THEMES.md)', () => {
  const shimPart = effects.slice(effects.indexOf('/* ---------- 77:'), effects.indexOf('/* ---------- 79:'));
  it('the shimmer, the comet and Shim.svelte', () => {
    expect(literals(shimPart)).toEqual([]);
    expect(literals(comet)).toEqual([]);
    expect(literals(read('ui/Shim.svelte'))).toEqual([]);
    expect(literals(read('ui/StateLabel.svelte'))).toEqual([]);
  });
  it('the scan finds a literal when there is one', () => {
    expect(literals('.x { color: #fff; }\n.y { background: rgb(0 0 0); }\n.z { border-color: red; }')).toHaveLength(3);
    expect(literals('.x { -webkit-mask: linear-gradient(#000 0 0); color: var(--color-red); }')).toEqual([]);
  });
});
