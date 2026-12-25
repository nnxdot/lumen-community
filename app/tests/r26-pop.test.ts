// Round 26, lane pop (docs/reports/R26-POP.md): Sam's 23, pop-ups that feel like pop-ups, and 21, dragging the window
// keeps Settings open. What the stylesheets promise (checks/r26pop.mjs proves it in a browser): every kind has an
// entrance and a way out, a closing one takes no clicks, a key's press and Effects Off and reduced motion have theirs,
// the shadows are four layers in the shadow's ink, the scrim behind a dialog is 40% (55% in dark); and where a dialog
// grows from.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { originFor } from '../src/lib/ui/pop-motion';
import { windowPress } from '../src/lib/ui/window-band';
import { pressOutside } from '../src/lib/ui/pop-press';

const SRC = path.join(__dirname, '../src');
const css = (f: string) => fs.readFileSync(path.join(SRC, f), 'utf8');
const inbox = css('lib/styles/inbox.css');
const r12 = css('lib/styles/r12-dialogs.css');
const app = css('app.css');
const dark = css('lib/styles/dark.css');

/** The declarations of the first rule whose selector is exactly `sel`. */
function rule(text: string, sel: string): string {
  const i = text.indexOf(sel + ' {');
  expect(i, sel).toBeGreaterThanOrEqual(0);
  return text.slice(i, text.indexOf('}', i));
}
const layers = (v: string) => {
  let depth = 0,
    n = 1;
  for (const ch of v) (depth += ch === '(' ? 1 : ch === ')' ? -1 : 0), (n += ch === ',' && depth === 0 ? 1 : 0);
  return n;
};
const token = (text: string, name: string, from = 0) => {
  const i = text.indexOf(`  ${name}:`, from);
  return text.slice(i + name.length + 3, text.indexOf(';', i)).trim();
};

describe('23: every pop-up comes in and goes out', () => {
  it('menus, dialogs, the command menu and scrims each have an entrance and a way out that takes no clicks', () => {
    for (const k of ['.pop', '.dialog', '.menu']) {
      expect(rule(inbox, `${k}[data-state='open']`)).toContain('animation: pop-in 0.22s var(--ease-out)');
      const out = rule(inbox, `${k}[data-state='closed']`);
      expect(out).toContain('animation: pop-out 0.14s var(--ease-in) forwards');
      expect(out).toContain('pointer-events: none !important');
    }
    expect(rule(inbox, ".scrim[data-state='closed']")).toContain('fade-out 0.14s');
    expect(rule(r12, "body:not([data-layout]) .sdlg[data-state='open']")).toContain('sdlg-in 0.22s');
    expect(rule(r12, "body:not([data-layout]) .sdlg[data-state='closed']")).toContain('sdlg-out 0.14s');
  });
  it('from 90%, by transform and opacity only', () => {
    const k = inbox.slice(inbox.indexOf('@keyframes pop-in'), inbox.indexOf('@keyframes fade-out'));
    expect(k).toContain('scale: 0.9;');
    expect(k).not.toMatch(/filter|blur|width|height|top|left/);
  });
  it('a key opens and closes it at once; Effects Off and reduced motion only fade it', () => {
    expect(r12).toMatch(/:root\[data-input='key'\] body :is\(\.pop, \.dialog, \.menu, \.sdlg, \.scrim\):is\(\[data-state='open'\], \[data-state='closed'\]\) \{\s*animation: none;/);
    expect(r12).toMatch(/:root\[data-effects='off'\] body :is\(\.pop, \.dialog, \.menu, \.sdlg\)\[data-state='open'\] \{\s*animation: fade 0\.12s/);
    const reduced = inbox.slice(inbox.indexOf('@media (prefers-reduced-motion: reduce)'));
    expect(reduced).toMatch(/:is\(\.pop, \.dialog, \.menu, \.sdlg\)\[data-state='open'\] \{\s*animation: fade 0\.12s ease !important/);
    expect(r12).not.toMatch(/blur\(|backdrop-filter/);
  });
  it('behind a dialog the page steps back to 98.5%, not behind a menu', () => {
    expect(r12).toContain("body:not([data-layout]):has(> .scrim[data-state='open'] ~ :is(.dialog, .sdlg)) .win {\n  scale: 0.985;");
  });
});

describe('23: the shadows and the scrim', () => {
  it('a pop-up, a dialog, a toast and a sheet cast four layers in the shadow ink', () => {
    for (const n of ['--shadow-pop', '--shadow-menu', '--shadow-toast', '--shadow-sheet']) {
      const v = token(app, n);
      expect(layers(v), n).toBe(4);
      expect(v).not.toMatch(/#[0-9a-f]|\brgba?\(|hsla?\(/i);
      expect(v).toContain('var(--color-shade)');
    }
  });
  // Round 27 (Sam's 85): the lit top edge inside a pop-up read as a second, smaller ground; only the lit edge stays.
  it('in dark, a lit edge, no line inside it, and no colour of its own', () => {
    const at = dark.indexOf(":root[data-theme='dark'] {");
    for (const n of ['--shadow-pop', '--shadow-menu', '--shadow-toast', '--shadow-sheet']) {
      const v = token(dark, n, at);
      expect(v).toContain('0 0 0 1px var(--color-raise-line)');
      expect(v).not.toContain('inset');
      expect(v).not.toMatch(/#[0-9a-f]|\brgba?\(|hsla?\(/i);
    }
  });
  it('the scrim behind a dialog is 40% in light, 55% in dark, and the theme file says so', () => {
    expect(token(dark, '--color-scrim-dialog')).toBe('rgba(38, 30, 20, 0.4)');
    expect(token(dark, '--color-scrim-dialog', dark.indexOf(":root[data-theme='dark'] {"))).toBe('rgba(0, 0, 0, 0.55)');
    expect(rule(inbox, '.scrim')).toContain('background: var(--color-scrim-dialog)');
    const lumen = JSON.parse(fs.readFileSync(path.join(SRC, 'lib/theme/builtin/lumen.json'), 'utf8'));
    expect(JSON.stringify(lumen)).toContain('"scrim-dialog":"#261e1466"');
    expect(JSON.stringify(lumen)).toContain('"scrim-dialog":"#0000008c"');
  });
  it('a dialog has 16 px corners from the radius tokens', () => {
    expect(app).toContain('--radius-16: calc(16px * var(--radius-scale, 1));');
    expect(rule(inbox, '.dialog')).toContain('border-radius: var(--radius-16)');
  });
});

describe('23: a dialog grows out of its key', () => {
  const box = { left: 100, top: 100, width: 400, height: 200 };
  it('the key inside or near the box: its centre', () => {
    expect(originFor(300, 200, box)).toBe('50% 50%');
    expect(originFor(480, 320, box)).toBe('95% 110%');
  });
  it('a key far away: kept to a little outside the box', () => {
    expect(originFor(-500, 900, box)).toBe('-10% 115%');
    expect(originFor(2000, -400, box)).toBe('110% -10%');
  });
});

describe('21: the window stays the window over a dialog', () => {
  it('a press on a scrim within the bars\' 46 px, on a computer, is the window\'s', () => {
    const scrim = { matches: (q: string) => q === '.scrim' } as unknown as Element;
    const pane = { matches: () => false } as unknown as Element;
    expect(windowPress(scrim, 14, undefined)).toBe(true);
    expect(windowPress(scrim, 45, undefined)).toBe(true);
    expect(windowPress(scrim, 46, undefined)).toBe(false);
    expect(windowPress(scrim, 14, 'phone')).toBe(false);
    expect(windowPress(pane, 14, undefined)).toBe(false);
    expect(windowPress(null, 14, undefined)).toBe(false);
  });
  it('it is stopped on the window before Bits UI hears it, and drags the window in the app', () => {
    const w = css('lib/ui/window-band.ts');
    expect(w).toContain("window.addEventListener('pointerdown', (e) => ours(e) && e.stopPropagation(), true)");
    expect(w).toContain('w.startDragging()');
    expect(w).toContain('w.toggleMaximize()');
    expect(css('lib/ui/Menu.svelte')).toContain('installWindowBand();');
  });
  it('Settings keeps the window\'s keys and drag regions out of its outside press', () => {
    expect(css('lib/screens/settings/SettingsDialog.svelte')).toContain(".wkeys, [data-tauri-drag-region]:not([data-tauri-drag-region=\"false\"])");
  });
});

describe('46: a menu opened from inside a small pop-up keeps it open', () => {
  /** A stand-in element: its ancestors' selectors, and what it holds. */
  const el = (sel: string[], inside: unknown[] = []) => {
    const me = { nodeType: 1, parentElement: null, closest: (q: string) => (q.split(', ').some((x) => sel.includes(x)) ? {} : null), contains: (x: unknown): boolean => x === me || inside.includes(x) };
    return me as unknown as Element;
  };
  const row = el([]);
  const box = el(['.pop'], [row]);
  const key = el([], []);
  it('a press in the pop-up or on its key is not outside it', () => {
    expect(pressOutside(row, box, key)).toBe(false);
    expect(pressOutside(key, box, key)).toBe(false);
  });
  it('a press in a device\'s or a project\'s menu, a dialog or their scrims is not outside it', () => {
    for (const s of ['.pop', '[role=menu]', '[role=dialog]', '[role=alertdialog]', '.scrim', '.cxscrim']) expect(pressOutside(el([s]), box, key), s).toBe(false);
  });
  it('a press anywhere else is', () => {
    expect(pressOutside(el([]), box, key)).toBe(true);
    expect(pressOutside({ nodeType: 3, parentElement: el(['[role=menu]']) } as unknown as Node, box, key)).toBe(false);
    expect(pressOutside(null, box, key)).toBe(false);
  });
  it('the pop-up uses it', () => {
    expect(css('lib/places/Pop.svelte')).toContain('if (box && pressOutside(e.target, box, anchor)) close(false);');
  });
});

describe('C3: a sheet whose rows come after it is up still knows it scrolls', () => {
  it('its rows, and each row added, are watched, not its body alone', () => {
    const s = css('lib/phone/Sheets.svelte');
    expect(s).toContain('for (const c of b.children) ro.observe(c);');
    expect(s).toContain("mo.observe(b, { childList: true });");
  });
});
