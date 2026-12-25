// @ts-nocheck
// node tools/accents.mjs : works out the light theme's warm greys (round 14's Warm paper; they were each accent's greys
// tinted toward it, polish 50) and each accent's own colours, and checks every text pair at 4.5:1. Its output is what
// src/app.css holds under :root[data-accent]; run it again after changing an accent.
const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
const toHex = (c) => '#' + c.map((v) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, '0')).join('');
const lin = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const gam = (v) => (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);
function oklab([r, g, b]) { [r, g, b] = [r, g, b].map(lin);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b), m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b), s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s]; }
function rgb([L, a, b]) { const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3, m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3, s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s].map(gam); }
const lch = (h) => { const [L, a, b] = oklab(hex(h)); return [L, Math.hypot(a, b), Math.atan2(b, a)]; };
const fromLch = ([L, C, H]) => toHex(rgb([L, C * Math.cos(H), C * Math.sin(H)]));
const lum = (h) => { const [r, g, b] = hex(h).map(lin); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
export const cr = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
const NEUTRAL = { ground2: '', side: '', s1: '', s2: '', hov: '', rule: '', line: '', ctl: '', m1: '', m2: '' };
// Round 26 (lane look, item 35): the teal is the approved drawing's, a step deeper (gen7.py NEW_L).
const ACCENTS = { teal: '#0c6f61', blue: '#2459b8', plum: '#7a3e8e', orange: '#b8501f', ink: '#1d1d1c' };
// Round 14, the Warm paper finish (Sam, 2026-11-30): the light theme's grounds and greys are warm off-whites in every
// accent, so the accent is left for its small marks. Round 26 (lane look, item 35; Sam approved drawing
// r26-notes/7-colours.html, "Colors for base Next look is good"): the drawing's values are pinned (gen7.py NEW_L): the
// thread's ground lighter and the list a step deeper so the two panes read as two, lines and rules a step stronger, the
// text in three clear steps, cards, pop-ups and the message box white. What the drawing doesn't show is carried along
// between them: the sidebar's ground and the hover fill as deep as the third grey still holds 4.6:1 on them (at the
// list's hue), the fills a card's head and the phone use between the list and the soft fill, the controls' edge as much
// stronger as the lines. The chosen row (sel) is no grey any more: the accent's pale tint (app.css, var(--color-acc-pale)).
export const WARM_LIGHT = { g: '#fbfaf7', raise: '#ffffff', side: '#eeebe4', s2: '#e6e2da', rule: '#e4dfd6', line: '#d6d0c5', m1: '#4b4741', m2: '#67625a', mine: '#e8e3d8' };
const G_L = lch(WARM_LIGHT.g)[0];
const mixed = (a, b, p) => toHex(hex(a).map((v, i) => v * p + hex(b)[i] * (1 - p)));
{
  const [lL, lC, lH] = lch(WARM_LIGHT.side);
  let gs = WARM_LIGHT.side;
  for (let L = lL; L > 0.8; L -= 0.001) { const c = fromLch([L, lC, lH]); if (cr(WARM_LIGHT.m2, c) >= 4.75) gs = c; else break; }
  WARM_LIGHT.ground2 = gs;
  WARM_LIGHT.hov = fromLch([lL - 0.018, lC, lH]);
  WARM_LIGHT.s1 = mixed(WARM_LIGHT.side, WARM_LIGHT.s2, 0.5);
  WARM_LIGHT.head = mixed(WARM_LIGHT.side, WARM_LIGHT.g, 0.7);
  WARM_LIGHT.pfill = mixed(WARM_LIGHT.s2, WARM_LIGHT.side, 0.6);
  WARM_LIGHT.pfill2 = WARM_LIGHT.s1;
  // The controls' edge: its step below the paper made as much stronger as the lines' (#ddd8cf to #d6d0c5 from the old paper).
  const was = { g: '#f7f5f1', line: '#ddd8cf', ctl: '#cfc8be' };
  const k = (G_L - lch(WARM_LIGHT.line)[0]) / (lch(was.g)[0] - lch(was.line)[0]);
  const [cL, cC, cH] = lch(was.ctl);
  WARM_LIGHT.ctl = fromLch([G_L - (lch(was.g)[0] - cL) * k, cC, cH]);
  WARM_LIGHT['dot-off'] = '#c0bcb4';
}
const out = {};
for (const [name, acc] of Object.entries(ACCENTS)) {
  const H = lch(acc)[2]; const set = {};
  for (const k of Object.keys(NEUTRAL)) set[k] = WARM_LIGHT[k];
  const [La] = lch(acc);
  set.acc = acc; set.on = '#ffffff';
  set.accHov = name === 'ink' ? '#000000' : name === 'teal' ? '#09584d' : fromLch([La - 0.07, lch(acc)[1], H]);
  // Rings and pale fills: the accent laid over the paper (16% and 12%; the chosen row is the pale one). Teal's pale is the
  // drawing's own.
  const mix = (p) => mixed(acc, WARM_LIGHT.g, p);
  set.ring = mix(0.16); set.pale = name === 'teal' ? '#d9ebe5' : mix(0.12);
  set.sel = set.pale;
  // The sidebar's chosen fill: the accent's tint on the sidebar's deeper ground (8%), so it stands apart from it.
  set.sideSel = mixed(acc, WARM_LIGHT.ground2, 0.08);
  // The accent as text: itself, or (orange) made darker at its hue until it holds 4.6:1 on its own tints and the fills.
  let tx = acc;
  for (let L = La; [ '#ffffff', WARM_LIGHT.g, WARM_LIGHT.side, set.pale, set.ring].some((g) => cr(tx, g) < 4.6); L -= 0.004) tx = fromLch([L, lch(acc)[1], H]);
  set.tx = tx;
  out[name] = set;
}
const GROUNDS = ['#ffffff', WARM_LIGHT.g, WARM_LIGHT.raise, 'side', 'ground2', 's1', 's2', 'hov', 'sel'];
let bad = 0;
for (const [name, s] of Object.entries(out)) {
  const g = (k) => (k.startsWith('#') ? k : s[k]);
  for (const t of ['m1', 'm2']) for (const gr of GROUNDS) { const c = cr(s[t], g(gr)); if (c < 4.5) { bad++; console.log('LOW', name, t, 'on', gr, c.toFixed(2)); } }
  for (const [a, b] of [['on', 'acc'], ['on', 'accHov'], ['tx', '#ffffff'], ['tx', WARM_LIGHT.g], ['tx', WARM_LIGHT.side], ['tx', 'pale'], ['tx', 'ring'], ['tx', 'sel'], ['m1', 'sideSel']]) { const c = cr(g(a), g(b)); if (c < 4.5) { bad++; console.log('LOW', name, a, 'on', b, c.toFixed(2)); } }
}
if (import.meta.url === `file://${process.argv[1]}`) { console.log(JSON.stringify({ WARM_LIGHT, out }, null, 1)); console.log('low pairs', bad); }
export const ACCENT_SETS = out;
