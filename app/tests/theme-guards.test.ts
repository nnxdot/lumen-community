// Round 23, lane themes (Sam, 2026-12-04: "make sure themes adapt to all our changes today and the guidelines do as
// well and none existing break and no new ones break themselves"). The guards that keep docs/THEMES.md true for every
// file under src/lib, including the ones later lanes add, with no list of files to keep up to date:
//   - colour: no colour written into a stylesheet, markup or code but where a token is defined (a short list of
//     places, each with its reason), and every colour token defined in a stylesheet is one a theme can set;
//   - shape and type: no new corner in pixels (the files that have them today may only lose them), and fonts only
//     through the theme's font variables;
//   - icons: every icon name the app draws is in Lumen's own set, in Phosphor's pixel set and among the names an icon
//     set must cover;
//   - tokens: Next's own file and Phosphor's give every token, every text token is held to 4.5:1 somewhere, the
//     engine and the app check the same pairs, and the agents' theme tool names every agent a mark is for.
// Folds the per-lane scans of round 22 (agentsview-r22-theme, newproject-r22-colours, reach-theme, cloud-mine-colours),
// which stay as they are.
import { describe, expect, it, vi } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { APP, LIB, libFiles, literals, pixelRadii, fontFamilies, stripComments } from './theme-scan';
import { CONTRAST_PAIRS, APP_ICON_NAMES, CSS_HOOKS, checkTheme } from '../src/lib/theme/format';
import { MARK_AGENTS } from '../src/lib/marks/rules';
import type { Theme } from '../src/lib/protocol/types-themes';
import { appNames } from '../tools/pixel-icons.mjs';

const NEXT = path.resolve(APP, '..');
// The external drive reads slowly: each file once.
const TEXT = new Map<string, string>();
const read = (f: string) => TEXT.get(f) ?? (TEXT.set(f, fs.readFileSync(path.join(LIB, f), 'utf8')), TEXT.get(f)!);
const json = (p: string) => JSON.parse(fs.readFileSync(p, 'utf8'));
const LUMEN = json(path.join(LIB, 'theme/builtin/lumen.json')) as Theme;
const PHOSPHOR = json(path.join(LIB, 'theme/builtin/phosphor.json')) as Theme;
const TOKEN_NAMES = new Set([...Object.keys(LUMEN.modes.light), ...Object.keys(LUMEN.modes.dark)]);
const FILES = libFiles();
vi.setConfig({ testTimeout: 120_000 });

/** Where a colour may be written, and why. Everything else takes its colours from the theme's tokens. */
const COLOUR_PLACES: [RegExp, string][] = [
  [/^engine\/mock\//, 'the browser stand-in engine: made-up data (agents, bots, projects, replies)'],
  [/^theme\/accents\.ts$/, "each accent's token values, the accent rows of Next's token layer"],
  [/^accent\.ts$/, "each accent's swatch, the same values as the accent tokens"],
  [/^theme\/reset\.css$/, "the reset key is drawn in Next's own values on purpose, so no theme reaches it (THEMES.md)"],
  [/^theme\/format\.ts$/, "the checker's own data"],
  [/^faces\.ts$/, "agents' and bots' face colours are data, darkened for the white face ink"],
  [/^bots\/palette\.ts$/, 'the colours a person picks for a bot: data'],
  [/^screens\/settings\/Projects\.svelte$/, 'the colours a person picks for a project: data'],
  [/^terminal\/XTerm\.svelte$/, "the terminal's own 16-colour palette, checked on its own ground"],
  [/^devices\/Qr\.svelte$/, 'a pairing code is dark on white in every theme, or a camera cannot read it'],
  [/^shell\/tauri\.ts$/, "the pairing scan's words over the live camera on a phone"],
  [/^preview\/host\.ts$/, "the demo page Preview shows: a web page's own colours"],
  [/^media\/Markup\.svelte$/, 'mark-up pens drawn on a picture: the colour the pen is named for'],
  [/^dots\/paint\.ts$/, "a 1-pixel canvas that reads a token's value back"],
  [/^pets\/sprites\.ts$/, "the four built-in composer pets' palettes are their pixel art (R24-PETS.md; Sam approved them as drawn)"],
];
/** Custom properties, other than colour tokens, that may hold a colour, and why. */
const PROP_PLACES: [RegExp, RegExp, string][] = [
  [/.*/, /^--shadow-/, "a shadow's depth (Phosphor's look sets every one to none)"],
  [/^phosphor\/phosphor\.css$/, /^--oil-\d$/, "Phosphor's oil, its material"],
  [/^styles\/dark\.css$/, /^--face-ink$/, "the white of a face's letter on a data colour (faces.ts darkens for it)"],
  [/^screens\/settings\/r9\.css$/, /^--p[gsbt]$/, "Settings' drawing of Next's own light and dark"],
  [/^screens\/git\/ghlook\.css$/, /^--gh-merged(bg)?$/, "GitHub's own purple for a merged pull request"],
];
/** Colour tokens a stylesheet defines that are not in Next's theme file, and why a theme does not set them. */
const OWN_INKS: [RegExp, string][] = [
  [/^mk-(red|yellow|green|blue|black|white)$/, 'the mark-up pens: a picture is marked in the colour the pen is named for'],
  [/^ser[1-8]$/, 'a chart series keeps its colour in every chart and every theme (media.css)'],
];

describe('colours come from the theme', () => {
  const found = FILES.flatMap((f) => literals(read(f)).map((l) => ({ f, ...l })));

  it('no colour is written in outside the places tokens are defined', () => {
    const bad = found
      .filter((l) => !l.prop)
      .filter((l) => !COLOUR_PLACES.some(([re]) => re.test(l.f)))
      .map((l) => `${l.f}:${l.line}: ${l.what} in \`${l.text}\` (use a token: var(--color-<name>), names in theme/builtin/lumen.json)`);
    expect(bad).toEqual([]);
  });
  it('a custom property holds a colour only where it is a token, or listed with its reason', () => {
    const bad = found
      .filter((l) => l.prop && !l.prop.startsWith('--color-'))
      .filter((l) => !COLOUR_PLACES.some(([re]) => re.test(l.f)) && !PROP_PLACES.some(([fre, pre]) => fre.test(l.f) && pre.test(l.prop!)))
      .map((l) => `${l.f}:${l.line}: ${l.prop} holds ${l.what}`);
    expect(bad).toEqual([]);
  });
  it('every colour token a stylesheet defines is one a theme can set', () => {
    const bad = found
      .filter((l) => l.prop?.startsWith('--color-'))
      .map((l) => ({ ...l, token: l.prop!.slice('--color-'.length) }))
      .filter((l) => !TOKEN_NAMES.has(l.token) && !OWN_INKS.some(([re]) => re.test(l.token)) && !COLOUR_PLACES.some(([re]) => re.test(l.f)))
      .map((l) => `${l.f}:${l.line}: --color-${l.token} is not in theme/builtin/lumen.json: define it at :root in a stylesheet the first page loads (styles/dark.css) and run node tools/theme-lumen.mjs --write`);
    expect(bad).toEqual([]);
  });
  it('the scan finds what it looks for, and only that', () => {
    const w = (s: string) => literals(s).map((l) => l.what);
    expect(w('a { color: #fff; background: rgb(0 0 0); border: 1px solid red }')).toEqual(['#fff', 'rgb(0 0 0)', 'red']);
    expect(w("x.style.color = 'rgba(1, 2, 3, 0.5)';")).toEqual(['rgba(1, 2, 3, 0.5)']);
    expect(w('a { color: var(--color-red); background: transparent } /* #fff */ // #000')).toEqual([]);
    expect(w('a { mask: linear-gradient(#000 0 0) content-box,\n    linear-gradient(#000 0 0); }')).toEqual([]);
    expect(w('const c = `rgb(${a.join(",")})`; const href = "#top";')).toEqual([]);
    expect(w('<path fill="#1c1c1b" />')).toEqual(['#1c1c1b']);
    expect(literals('  --color-acc: #0f6b5f;')[0].prop).toBe('--color-acc');
  });
});

describe("Next's theme file and Phosphor's give every token", () => {
  it('Next gives each token in light and in dark (keyhov: Tailwind leaves out an unused @theme value)', () => {
    const l = new Set(Object.keys(LUMEN.modes.light));
    const d = new Set(Object.keys(LUMEN.modes.dark));
    expect([...d].filter((k) => !l.has(k) && k !== 'keyhov')).toEqual([]);
    expect([...l].filter((k) => !d.has(k))).toEqual([]);
  });
  // A token Phosphor leaves out keeps Next's value (THEMES.md); these are the ones it means to.
  // Round 28: and the effort capsule's colours, which follow its accent (theme/effort.ts).
  const PHOSPHOR_KEEPS_NEXT = /^(tile-.+|on-fill|shade|effort-.+)$/;
  for (const m of ['light', 'dark'] as const)
    it(`Phosphor gives every token in ${m}, or means to keep Next's`, () => {
      const own = PHOSPHOR.modes[m] ?? {};
      expect([...TOKEN_NAMES].filter((k) => !(k in own) && !PHOSPHOR_KEEPS_NEXT.test(k) && k in (LUMEN.modes[m] ?? {}))).toEqual([]);
    });
  it('both built-in themes pass the checks', () => {
    expect(checkTheme(LUMEN)).toEqual([]);
    expect(checkTheme(PHOSPHOR)).toEqual([]);
  });
  it('every token that colours words is held to 4.5:1 on a ground', () => {
    const fg = new Set(CONTRAST_PAIRS.map(([f]) => f));
    // A token's name says it is words: ...tx, ...-on, ...lab, on-fill. The ones that are words but checked another way:
    const OTHER = new Set(['ink-key-tx']);
    const words = [...TOKEN_NAMES].filter((k) => /(^|-)tx$|tx$|-on$|lab$|^on-/.test(k) && !/^knob-on$|^dot-on$/.test(k));
    expect(words.filter((k) => !fg.has(k) && !OTHER.has(k))).toEqual([]);
    expect([...fg].filter((k) => !TOKEN_NAMES.has(k))).toEqual([]);
    expect(CONTRAST_PAIRS.map(([, g]) => g).filter((k) => !TOKEN_NAMES.has(k))).toEqual([]);
  });
  it('the engine checks the same pairs as the app', () => {
    const rs = fs.readFileSync(path.join(NEXT, 'crates/lumen-proto/src/theme.rs'), 'utf8');
    const block = rs.slice(rs.indexOf('pub const CONTRAST_PAIRS'), rs.indexOf('];', rs.indexOf('pub const CONTRAST_PAIRS')));
    const engine = [...stripComments(block).matchAll(/\("([^"]+)",\s*"([^"]+)"\)/g)].map((m) => `${m[1]} on ${m[2]}`);
    expect(engine).toEqual(CONTRAST_PAIRS.map(([f, g]) => `${f} on ${g}`));
  });
  it('the engine and the app take the same hooks, and each hook is a class the app draws', () => {
    const rs = fs.readFileSync(path.join(NEXT, 'crates/lumen-proto/src/theme.rs'), 'utf8');
    const at = rs.indexOf('pub const CSS_HOOKS');
    const engine = [...stripComments(rs.slice(at, rs.indexOf('];', at))).matchAll(/"([a-z0-9-]+)"/g)].map((m) => m[1]);
    expect(engine).toEqual([...CSS_HOOKS]);
    const markup = FILES.filter((f) => f.endsWith('.svelte')).map(read).join('\n');
    // In a class="…" list, as class:hook, or as a word inside a class={…} expression.
    for (const h of CSS_HOOKS) expect(new RegExp(`class="[^"]*\\b${h}\\b[^"]*"|class:${h}\\b|class=\\{[^}]*\\b${h}\\b`).test(markup), h).toBe(true);
  });
  it("each agent with a colour of its own has a token, and the agents' theme tool names every agent a mark is for", () => {
    const tool = fs.readFileSync(path.join(NEXT, 'crates/lumen-engine/src/tools/mod.rs'), 'utf8');
    // The scope and token list may be joined with a multiline Rust concat!().
    const description = tool.match(/^\s*"theme" Themes\b[\s\S]*?(?=\s*=>)/m)?.[0] ?? '';
    for (const k of [...MARK_AGENTS.need, ...MARK_AGENTS.may]) expect(description, k).toContain(k);
    for (const k of [...TOKEN_NAMES].filter((t) => t.startsWith('ag-'))) expect(description, k).toContain(k);
    for (const k of ['on-fill', 'shade', 'meter-ok']) expect(description, k).toContain(k);
    expect(TOKEN_NAMES.has('ag-other')).toBe(true);
  });
});

describe('shape and type follow the theme', () => {
  const BASELINE_FILE = path.join(APP, 'tests/theme-guards-radii.json');
  const baseline = json(BASELINE_FILE) as Record<string, number>;
  it('square corners reach every corner a stylesheet writes in pixels', () => {
    expect(read('theme/theme.css')).toMatch(/:root\[data-look-square\] \*[^{]*\{\s*border-radius: 0 !important;/);
  });
  it('no new corner in pixels: a corner is a radius token (var(--radius-…)), 0, 50% or inherit', () => {
    const now: Record<string, number> = {};
    for (const f of FILES) {
      const n = pixelRadii(read(f)).length;
      if (n) now[f] = n;
    }
    const grew = Object.entries(now)
      .filter(([f, n]) => n > (baseline[f] ?? 0))
      .map(([f, n]) => `${f}: ${n} corners in pixels (${baseline[f] ?? 0} before): ${pixelRadii(read(f)).map((r) => `${r.line} ${r.value}`).join('; ')}`);
    expect(grew).toEqual([]);
    // A file that lost some keeps the lower count (write it down: node tests/theme-guards-radii.mjs).
    const fewer = Object.entries(baseline).filter(([f, n]) => (now[f] ?? 0) < n);
    if (fewer.length) console.log(`corners in pixels went down in ${fewer.length} files: run node tests/theme-guards-radii.mjs`);
  });
  const FONT_PLACES: [RegExp, string][] = [
    [/^engine\/mock\//, 'made-up data'],
    [/^theme\/reset\.css$/, "the reset key in Next's own font"],
    [/^phosphor\/phosphor\.css$/, "the @font-face that ships Silkscreen, Phosphor's title face"],
    [/^media\/media\.css$/, 'math is set in a math font'],
    [/^styles\/text-look\.css$/, "the reading face a person chooses (Serif) for a reply's words"],
    [/^preview\/host\.ts$/, "the demo page's own font"],
    [/^shell\/tauri\.ts$/, "the pairing scan's words over the camera"],
    [/^addons\/screens\/kit\.ts$/, "an add-on's font, read from the theme's own variables"],
  ];
  it('fonts only through the font variables (--font-body, --font-mono, --font-title)', () => {
    const bad = FILES.filter((f) => !FONT_PLACES.some(([re]) => re.test(f))).flatMap((f) => fontFamilies(read(f)).map((r) => `${f}:${r.line}: ${r.value}`));
    expect(bad).toEqual([]);
  });
});

describe('icons follow the theme', () => {
  // Lumen's own set: every table tools/pixel-icons.mjs reads (the first script's, the rest that load later, each
  // screen's own, the project marks and the viewer's `media:` names).
  const solar = new Set<string>(appNames());
  const pixel = json(path.join(APP, 'tools/pixel-icons.json')) as { map: Record<string, string>; old: Record<string, unknown>; new: Record<string, unknown> };
  const glyphs = new Set([...Object.keys(pixel.old), ...Object.keys(pixel.new)]);
  /** Every icon name written as a literal where an <Icon> is drawn: its name="…", or the quoted names in name={…}. */
  const used = new Map<string, string>();
  for (const f of FILES.filter((x) => x.endsWith('.svelte'))) {
    const t = stripComments(read(f));
    for (const m of t.matchAll(/<Icon\b([^>]*?)\/?>/g)) {
      const attr = m[1].match(/\bname=(?:"([^"]+)"|\{([^}]*)\})/);
      if (!attr) continue;
      const names = attr[1] ? [attr[1]] : [...attr[2].matchAll(/(?<![=!]==?\s*)'([a-z0-9][a-z0-9:-]*)'(?!\s*(?:[=!]==?|\?|\]))/g)].map((x) => x[1]);
      for (const n of names) if (!used.has(n)) used.set(n, f);
    }
  }
  it('finds the names', () => expect(used.size).toBeGreaterThan(80));
  it("every name drawn is in Lumen's own set", () => {
    expect([...used].filter(([n]) => !solar.has(n)).map(([n, f]) => `${n} (${f})`)).toEqual([]);
  });
  it('every name drawn has a 9x9 glyph in Phosphor (tools/pixel-icons.json map), so pixel icons swap it', () => {
    expect([...used].filter(([n]) => !(n in pixel.map)).map(([n, f]) => `${n} (${f})`)).toEqual([]);
    expect(Object.entries(pixel.map).filter(([, g]) => !glyphs.has(g)).map(([n, g]) => `${n} → ${g}`)).toEqual([]);
  });
  it("every name drawn is one an icon set must cover (APP_ICON_NAMES, which the engine's coverage check reads)", () => {
    expect([...used].filter(([n]) => !APP_ICON_NAMES.includes(n)).map(([n, f]) => `${n} (${f})`)).toEqual([]);
    // and every name in Lumen's own set: a later screen that draws it is covered by every set already.
    expect([...solar].filter((n) => !APP_ICON_NAMES.includes(n))).toEqual([]);
  });
});

describe('every theme that exists still passes, and the stress set', () => {
  const FIX = path.join(NEXT, 'fixtures');
  const kept: [string, Theme][] = [
    ['fixtures/protocol/theme.json', json(path.join(FIX, 'protocol/theme.json'))],
    ['fixtures/protocol/theme.minimal.json', json(path.join(FIX, 'protocol/theme.minimal.json'))],
    ['fixtures/protocol/theme-kept.json', json(path.join(FIX, 'protocol/theme-kept.json')).theme],
    ...(json(path.join(FIX, 'protocol/method.theme.list.reply.json')).themes as { theme: Theme }[]).map((k, i) => [`theme.list reply ${i} (${k.theme.id})`, k.theme] as [string, Theme]),
    // Paper, the example add-on's look before round 23 folded it into Next's own, as someone may still have it.
    ['crates/lumen-engine/tests/fixtures/look-paper.json', json(path.join(NEXT, 'crates/lumen-engine/tests/fixtures/look-paper.json'))],
    // The mock's Harbour (engine/mock/themes.ts, ?themes=agent): a theme that sets only its accent over Next's.
    ['Harbour', { ...LUMEN, id: 'harbour', name: 'Harbour', by: 'agent', modes: { light: { acc: '#2459b8', 'acc-hov': '#0e44a1', 'acc-tx': '#2459b8' }, dark: { acc: '#3167c8', 'acc-tx': '#629bff' } }, shape: { radius: 0.5 } } as Theme],
  ];
  for (const [what, t] of kept) it(`${what} passes over today's base`, () => expect(checkTheme(t)).toEqual([]));
  it("each accent as a theme's tokens passes over today's base", async () => {
    const { ACCENT_TOKENS } = await import('../src/lib/theme/accents');
    for (const [a, m] of Object.entries(ACCENT_TOKENS)) expect(checkTheme({ ...PHOSPHOR, id: `accent-${a}`, name: a, by: 'person', modes: m } as Theme), a).toEqual([]);
  });
  const stress = json(path.join(FIX, 'themes/stress.json')).themes as Theme[];
  for (const t of stress) it(`stress: ${t.name} passes`, () => expect(checkTheme(t)).toEqual([]));
  it('a saved theme the checks now refuse (the mock\'s ?themes=stale) is refused for its on-fill pair', () => {
    const meadow = { ...LUMEN, id: 'meadow', name: 'Meadow', by: 'person', modes: { light: { 'fill-green': '#9fdcb4' }, dark: {} } } as Theme;
    expect(checkTheme(meadow).join(' ')).toContain('on-fill on fill-green');
  });
});
