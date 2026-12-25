// The shell's feel (polish lane B, docs/reports/R4-SHELL.md): when a limit resets, the sidebar's own fills holding
// 4.5:1 in every accent, the lifted cards and key caps in the shared stylesheet, and a toast that reports a problem.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import { ACCENT_SETS, cr } from '../tools/accents.mjs';
import { ACCENTS } from '../src/lib/accent';
import { resetsIn, WB } from '../src/lib/words';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { App } from '../src/lib/state/app.svelte';
import { world } from '../src/lib/engine/mock/sets';

const shellCss = fs.readFileSync(new URL('../src/lib/styles/shell.css', import.meta.url), 'utf8');
const appCss = fs.readFileSync(new URL('../src/app.css', import.meta.url), 'utf8');
const sideFill = (a: string) => {
  const b = a === 'teal' ? shellCss.match(/:root \{([\s\S]*?)\}/)?.[1] : shellCss.match(new RegExp(`:root\\[data-accent='${a}'\\] \\{([\\s\\S]*?)\\}`))?.[1];
  // Round 26 (lane look, item 35): the sidebar's chosen fill is the accent's pale tint, as the chosen row is.
  const sel = b?.match(/--color-side-sel: (#[0-9a-f]{6}|var\(--color-acc-pale\))/)?.[1];
  return { hov: b?.match(/--color-side-hov: (#[0-9a-f]{6})/)?.[1], sel: sel === 'var(--color-acc-pale)' ? (ACCENT_SETS as Record<string, Record<string, string>>)[a].pale : sel };
};

describe('when a limit resets (43)', () => {
  const now = Date.UTC(2026, 10, 24, 12, 0);
  it('says minutes, hours and minutes, a weekday, then a date', () => {
    expect(resetsIn(now + 40 * 60_000, now)).toBe('resets in 40m');
    expect(resetsIn(now + (2 * 60 + 10) * 60_000, now)).toBe('resets in 2h 10m');
    expect(resetsIn(now + (4 * 60 + 2) * 60_000, now)).toBe('resets in 4h 02m');
    expect(resetsIn(now + 20_000, now)).toBe('resets in 1m');
    expect(resetsIn(now + 3 * 86_400_000, now)).toMatch(/^resets on [A-Z][a-z]+day$/);
    expect(resetsIn(now + 9 * 86_400_000, now)).toMatch(/^resets on /);
  });
  it('says nothing when the time is unknown or past', () => {
    expect(resetsIn(undefined, now)).toBeNull();
    expect(resetsIn(now - 1, now)).toBeNull();
    expect(resetsIn(now, now)).toBeNull();
  });
});

describe("the sidebar's own fills (6)", () => {
  it('each accent has them, darker than its ground, with ink and the second grey at 4.5:1 or more', () => {
    for (const a of ACCENTS) {
      const s = (ACCENT_SETS as Record<string, Record<string, string>>)[a];
      const f = sideFill(a);
      expect(f.hov, a).toBeTruthy();
      expect(f.sel, a).toBeTruthy();
      for (const g of [f.hov!, f.sel!]) {
        expect(cr('#1a1917', g), `${a} ink on ${g}`).toBeGreaterThanOrEqual(4.5);
        expect(cr(s.m1, g), `${a} m1 on ${g}`).toBeGreaterThanOrEqual(4.5);
        // A fill the ground shows through: visibly apart from the ground itself.
        expect(cr(s.ground2, g), `${a} fill against the ground`).toBeGreaterThan(1.03);
      }
      // An unselected row's grey (m2: the counts, "1 working") sits on the hover fill.
      expect(cr(s.m2, f.hov!), `${a} m2 on hover`).toBeGreaterThanOrEqual(4.5);
    }
  });
  it('the stylesheet is loaded after the inbox style, so it wins at the same weight', () => {
    expect(appCss.indexOf("styles/shell.css")).toBeGreaterThan(appCss.indexOf("styles/inbox.css"));
  });
});

describe('lifted cards (51) and key caps (52)', () => {
  it('cards, option cards, the composer and the usage card lift at radius 14; keys are radius 10', () => {
    expect(shellCss).toMatch(/\.card,\s*\.opt \{[^}]*box-shadow: var\(--shadow-lift\);[^}]*border-radius: var\(--radius-14\)/);
    // Round 14 (Warm paper): the message box is raised on its own shadow.
    expect(shellCss).toMatch(/\.win \.comp \{[^}]*box-shadow: var\(--shadow-raise\)/);
    expect(shellCss).toMatch(/\.usage \{[^}]*box-shadow: var\(--shadow-lift\)/);
    expect(shellCss).toMatch(/\.win \.btn \{\s*border-radius: var\(--radius-10\)/);
  });
  it('every key hint is a key: a --ctl border with a 2 px bottom, radius 5, weight 600', () => {
    expect(shellCss).toMatch(/\.kbd \{\s*border-color: var\(--ctl\);\s*border-bottom-width: 2px;\s*border-radius: 5px;\s*font-weight: 600;/);
  });
});

describe('a toast (28)', () => {
  it('reports something done with a tick; a problem or a hint has none', async () => {
    const app = new App(new MockEngine(world('demo'), { still: true, speed: 0 }), new URLSearchParams('data=demo&still=1'));
    app.say('Copied.');
    expect(app.toast?.note).toBeUndefined();
    app.warn('Pick an answer first.');
    expect(app.toast).toMatchObject({ text: 'Pick an answer first.', note: true });
    app.fail(new Error('x'));
    expect(app.toast?.note).toBe(true);
  });
  it("a machine's agents at work read as a sentence", () => {
    expect(WB.workingOn(['Claude Code'])).toBe('Claude Code working');
    expect(WB.workingOn(['Claude Code', 'Codex', 'Lumi'])).toBe('Claude Code, Codex and Lumi working');
  });
});
