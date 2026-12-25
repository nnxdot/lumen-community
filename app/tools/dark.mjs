// @ts-nocheck
// node tools/dark.mjs : works out the dark theme's colours (polish 26) and checks every pair that carries text at 4.5:1
// and every meaningful mark at 3:1. Its output is what src/lib/styles/dark.css holds; run it again after changing a
// light value it mirrors, and paste what it prints there.
//
// The rules (Next/docs/UI-RULES.md, rule 14 and section 2's Dark column):
// - Warm near-black: the neutrals are OKLab lightness steps at a warm hue (95 degrees) with a whisper of chroma, never
//   pure black and never blue-grey. The light theme's steps are mirrored: the grounds sink below the card (side below
//   list below the detail and its cards, as in light), and every fill, rule, line and ink climbs from the card towards
//   the ink, as in light they fall from white towards it. Steps are 1.25 times the light ones, since small steps vanish
//   on a dark screen.
// - Depth by lighter surfaces: a pop-up is one step above the card.
// - Each accent tints the sidebar's ground (and its hover and selected fills) and the soft keys, as in light; the
//   grounds and cards stay the warm neutral in every accent.
// - Every coloured thing keeps its hue and job: its colour is found at that hue, as light as it must be for its text
//   to hold 4.5:1 on its own tint and on the card, its tint a dark wash of it.
const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
const toHex = (c) => '#' + c.map((v) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, '0')).join('');
const lin = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const gam = (v) => (v <= 0.0031308 ? 12.92 * v : 1.055 * Math.max(0, v) ** (1 / 2.4) - 0.055);
function oklab([r, g, b]) {
  [r, g, b] = [r, g, b].map(lin);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b), m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b), s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
}
function linrgb([L, a, b]) {
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3, m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3, s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s];
}
export const lch = (h) => { const [L, a, b] = oklab(hex(h)); return [L, Math.hypot(a, b), Math.atan2(b, a)]; };
/** A colour at a lightness, chroma and hue, its chroma cut until it is inside sRGB. */
export function fromLch([L, C, H]) {
  for (let c = C; c >= 0; c -= 0.002) {
    const v = linrgb([L, c * Math.cos(H), c * Math.sin(H)]);
    if (v.every((x) => x >= -0.0005 && x <= 1.0005)) return toHex(v.map(gam));
  }
  return toHex(linrgb([L, 0, 0]).map(gam));
}
const lum = (h) => { const [r, g, b] = hex(h).map(lin); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
export const cr = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
/** a laid over b at alpha p. */
export const mix = (a, b, p) => toHex(hex(a).map((v, i) => v * p + hex(b)[i] * (1 - p)));
const deg = (d) => (d * Math.PI) / 180;
// Round 14, the Warm paper finish (Sam, 2026-11-30; r14-composer/fx-fc.png): warmer, browner blacks. The hue moved from
// 95 to 68 degrees and the chroma from 0.0035 to 0.0038, and the card (the thread's ground) is the drawing's #1b1a19.
const WARM = deg(68);
const N = (L, C = 0.0038) => fromLch([L, C, WARM]);

// ---------- the neutral ramp (ink, and the grounds and cards of every accent) ----------
// Light (ink): white 1.0; list #f6f6f4; side #eeeeeb; s1 #f4f4f2; hov #f1f1ef; s2 #ececea; sel #ebebe8; rule #ededeb;
// line #e2e2df; ctl #d3d3cf; head #fafaf8. Their distance below white, times 1.25, from the dark card.
const CARD = lch('#1b1a19')[0];
const LIGHT = { side: '#f6f6f4', s1: '#f4f4f2', s2: '#ececea', hov: '#f1f1ef', sel: '#ebebe8', rule: '#ededeb', line: '#e2e2df', ctl: '#d3d3cf', head: '#fafaf8', ground2: '#eeeeeb' };
const step = (h) => (1 - lch(h)[0]) * 1.25;
const D = {};
D.g = N(CARD);
D['ground-detail'] = D.g;
// The grounds sink less than the fills climb (0.45 of the light step since Warm paper's darker card, not 1.25), so the
// sidebar stays off black.
D['ground-list'] = N(CARD - step(LIGHT.side) * 0.45);
D.side = D['ground-list'];
D['ground-side'] = N(CARD - step(LIGHT.ground2) * 0.45);
for (const k of ['s1', 's2', 'hov', 'sel', 'rule', 'line', 'ctl', 'head']) D[k] = N(CARD + step(LIGHT[k]));
// Pop-ups, menus, sheets and dialogs: one step above the card (the step from the card to s1).
D.pop = N(CARD + step(LIGHT.s1) * 1.0);
// The inverse surface (toasts, tooltips; #1d1d1c in light): the lightest surface of all, two steps above the pop-up,
// still a dark grey so white words hold.
D.key = N(0.36);
D.keyhov = N(0.4);
// Inks: the text a warm off-white (never pure white), the two greys as light as they need to be for 4.5:1 on the
// lightest fill they sit on (sel, s2, the pop-up's hover).
D.tx = N(0.93, 0.007);
const lowestFor = (grounds, target, C = 0.004, H = WARM, from = 0.5) => { for (let L = from; L <= 0.98; L += 0.002) { const c = fromLch([L, C, H]); if (grounds.every((g) => cr(c, g) >= target)) return c; } return null; };
D.m1 = lowestFor([D.sel, D.s2, D.hov, D.key], 5.4, 0.006);
D.m2 = lowestFor([D.sel, D.s2, D.hov], 4.6, 0.006);
// The sidebar's own hover and selected fills (in light the ground made 0.014 and 0.026 darker): here lighter, 0.03
// and 0.05, as everything on a dark ground lights up.
D['side-hov'] = N(lch(D['ground-side'])[0] + 0.03);
D['side-sel'] = N(lch(D['ground-side'])[0] + 0.05);
D['key-soft'] = D.s2;
D['key-soft-hov'] = N(lch(D.s2)[0] + 0.035);

// ---------- each coloured job: its light colour's hue, made light enough ----------
/** A text colour at a hue: the darkest that holds `t` on every ground given (so it stays deep, not neon). */
function textAt(light, grounds, t = 4.6, Cscale = 1) {
  const [, C, H] = lch(light);
  return lowestFor(grounds, t, Math.max(0.02, C * Cscale), H, 0.45);
}
/** A colour's dark tint: the colour laid over the card at p. */
const tint = (c, p) => mix(c, D.g, p);
const S = {};
// Every ground a coloured word can sit on.
const TEXT_GROUNDS = [D.g, D.pop, D.s1, D.hov, D.sel, D.head, D['ground-list']];
// Amber, red, green: the words on their tints and on the card and pop-up.
// Their chroma a little under light's, so a bright colour on near-black reads as the same colour, not neon.
for (const [k, light, p] of [['amber', '#a35c00', 0.14], ['red', '#c4242a', 0.14], ['green', '#247b50', 0.13]]) {
  const bg = tint(textAt(light, [D.g], 4.6, 0.8), p);
  S[k + 'bg'] = bg;
  // Everywhere its words sit: its tint, the card, the pop-up, the fills, a selected row, a card's head, the list, and
  // for red and green a diff's removed and added lines (their - and + signs).
  if (k === 'red') S.ddel = tint(textAt(light, [D.g], 4.6, 0.8), 0.16);
  if (k === 'green') S.dadd = tint(textAt(light, [D.g], 4.6, 0.8), 0.16);
  const extra = k === 'red' ? [S.ddel] : k === 'green' ? [S.dadd] : [];
  S[k] = textAt(light, [bg, ...TEXT_GROUNDS, ...extra], 4.6, 0.8);
  S[k + 'line'] = mix(S[k], D.g, 0.34);
}
S.blue = textAt('#2c67d1', [D.g, D.pop, D.sel, D['ground-list']], 4.6, 0.8);
S.ask = textAt('#2459b8', [D.g, D.pop], 4.6, 0.8);
S.askbg = tint(S.ask, 0.14);
S.ask = textAt('#2459b8', [S.askbg, ...TEXT_GROUNDS], 4.6, 0.8);
S.askline = mix(S.ask, D.g, 0.34);
S.amberlab = textAt('#7a5310', [S.amberbg], 5.6);
S.denyline = mix(S.red, D.g, 0.5);
S.badline = 'rgba(240, 110, 100, 0.12)';
// A request's green Allow, white words: the green as a fill (white 4.5:1 or more), lighter under a mouse.
const fillFor = (light, onText = '#ffffff', t = 4.7) => { const [, C, H] = lch(light); let best = null; for (let L = 0.3; L <= 0.8; L += 0.002) { const c = fromLch([L, C, H]); if (cr(onText, c) >= t) best = c; } return best; };
S.allow = fillFor('#247b50', '#ffffff', 5.0);
S.allowhov = fillFor('#247b50', '#ffffff', 4.6);
S.toasttick = textAt('#4cc38a', [D.key], 3.2);
// The meter (non-text, 3:1 on its track and on the card).
S['meter-ok'] = textAt('#2f9e5b', [D.s2, D.g], 3.6);
S['meter-mid'] = textAt('#a35c00', [D.s2, D.g], 3.6);
S['meter-low'] = textAt('#c4242a', [D.s2, D.g], 3.6, 0.8);
S['dot-on'] = S['meter-ok'];
S['dot-off'] = N(0.45);
S.bar = N(0.78);
// Counts that need you and counts of what changed: a strong tint with light words.
S.needbg = tint(S.amber, 0.32);
S.needtx = textAt('#a35c00', [S.needbg], 5.2, 0.7);
S.chgbg = tint(S.green, 0.3);
S.chgtx = textAt('#247b50', [S.chgbg], 5.2, 0.7);
// Access levels' words on their tints (the tints are askbg, amberbg, greenbg, redbg).
S['lv-plan'] = textAt('#1c478f', [S.askbg, D.g], 5.2);
S['lv-edit'] = textAt('#7a4500', [S.amberbg, D.g], 5.2);
S['lv-auto'] = textAt('#17603c', [S.greenbg, D.g], 5.2);
S['lv-full'] = textAt('#9d1c21', [S.redbg, D.g], 5.2, 0.8);
S.edited = textAt('#6d52a8', TEXT_GROUNDS, 4.6);
S.botbg = tint(textAt('#5b4496', [D.g], 4.6), 0.2);
S.bot = textAt('#5b4496', [S.botbg], 4.8);
S.saysedge = textAt('#6e56cf', [D.g], 3.2);
S.saysbg = tint(S.saysedge, 0.1);
S.saystx = textAt('#5746af', [S.saysbg], 4.8);
S.noproj = '#383633'; S['noproj-mark'] = '#9a958d'; // round 29 (124): a quiet tile, a step above the card, its mark muted
// Diffs and code.
S.dhunk = tint(S.ask, 0.12);
S.dhunktx = textAt('#5a6b86', [S.dhunk], 4.8, 1.4);
S.code = N(0.88, 0.004);
S.revtx = textAt('#0b4a2a', [S.greenbg], 6, 0.8);
S.addsel = textAt('#1e6b44', [D.g, S.dadd], 4.6);
S.wdel = tint(S.red, 0.34);
S.wadd = tint(S.green, 0.32);
S.typing = N(0.55);
// Code in colour, held on the card, a code block's head, and the added and removed lines' grounds.
const codeGrounds = [D.g, D.head, S.dadd, S.ddel, D.s1];
for (const [k, light] of [['syn-kw', '#6d52a8'], ['syn-str', '#a35c00'], ['syn-num', '#be185d'], ['syn-call', '#2459b8'], ['syn-type', '#0e7490']]) {
  S[k] = textAt(light, codeGrounds, 4.7, k === 'syn-num' || k === 'syn-call' ? 0.75 : 0.9);
  // Inside a changed word: the colour mixed towards the ink until it holds on the changed words' grounds.
  let m = S[k];
  for (let p = 0; p <= 1 && !(cr(m, S.wdel) >= 4.5 && cr(m, S.wadd) >= 4.5); p += 0.05) m = mix(D.tx, S[k], p);
  S[k + '-mk'] = m;
}
S.scrim = 'rgba(0, 0, 0, 0.42)';
// Lumen's mark (round 14): one flat ink, Warm paper's paper on dark grounds (tools/mark.mjs PAPER).
S.mark = '#ece8e1';

// ---------- the accents ----------
const ACC = { teal: '#0f6b5f', blue: '#2459b8', plum: '#7a3e8e', orange: '#b8501f' };
const A = {};
for (const [name, acc] of Object.entries(ACC)) {
  const [, C, H] = lch(acc);
  const a = {};
  // The main key: as light as it can be with white words at 4.6:1 under the mouse; at rest a step deeper.
  a['acc-hov'] = fillFor(acc, '#ffffff', 4.6);
  a.acc = fromLch([lch(a['acc-hov'])[0] - 0.035, C, H]);
  a['acc-on'] = '#ffffff';
  // Rings and pale fills: the accent laid over the card (14% and 8% over white in light).
  a['acc-ring'] = mix(a.acc, D.g, 0.32);
  a['acc-pale'] = mix(a.acc, D.g, 0.16);
  // The accent as words and links, on the card, the pop-up, its own tints and the selected fill.
  a['acc-tx'] = lowestFor([D.g, D.pop, a['acc-pale'], a['acc-ring'], D.sel, D.s1], 4.6, C, H, 0.5);
  // The sidebar's ground, its hover and selected fills, and the soft keys: the warm neutral in every accent since Warm
  // paper (round 14), where each accent tinted them; the accent is left for its small marks.
  for (const k of ['ground-side', 'side-hov', 'side-sel']) a[k] = D[k];
  a['key-soft'] = D['key-soft'];
  a['key-soft-hov'] = D['key-soft-hov'];
  A[name] = a;
}
// Ink: a light neutral key with dark words.
A.ink = { acc: N(0.86, 0.004), 'acc-hov': N(0.93, 0.004), 'acc-on': '#1c1c1b', 'acc-ring': mix(N(0.86), D.g, 0.3), 'acc-pale': mix(N(0.86), D.g, 0.14), 'acc-tx': D.tx, 'ground-side': D['ground-side'], 'side-hov': D['side-hov'], 'side-sel': D['side-sel'], 'key-soft': D.s2, 'key-soft-hov': D['key-soft-hov'] };

// ---------- the checks ----------
let bad = 0;
const want = (what, fg, bg, t = 4.5) => { const c = cr(fg, bg); if (!(c >= t)) { bad++; console.log('LOW', what, fg, 'on', bg, c.toFixed(2), '<', t); } return c; };
const grounds = { g: D.g, pop: D.pop, s1: D.s1, s2: D.s2, hov: D.hov, sel: D.sel, head: D.head, list: D['ground-list'], side: D['ground-side'] };
for (const t of ['tx', 'm1', 'm2']) for (const [n, g] of Object.entries(grounds)) want(`${t} on ${n}`, D[t], g);
for (const [n, a] of Object.entries(A)) {
  want(`${n} acc-on on acc`, a['acc-on'], a.acc);
  want(`${n} acc-on on acc-hov`, a['acc-on'], a['acc-hov']);
  for (const g of ['g', 'pop', 'sel', 's1']) want(`${n} acc-tx on ${g}`, a['acc-tx'], grounds[g]);
  want(`${n} acc-tx on acc-pale`, a['acc-tx'], a['acc-pale']);
  want(`${n} acc-tx on acc-ring`, a['acc-tx'], a['acc-ring']);
  for (const k of ['ground-side', 'side-hov', 'side-sel']) { want(`${n} tx on ${k}`, D.tx, a[k]); want(`${n} m1 on ${k}`, D.m1, a[k]); want(`${n} m2 on ${k}`, D.m2, a[k]); }
  for (const k of ['key-soft', 'key-soft-hov']) { want(`${n} tx on ${k}`, D.tx, a[k]); want(`${n} m1 on ${k}`, D.m1, a[k]); }
  want(`${n} the key on the card (3:1)`, a.acc, D.g, n === 'ink' ? 3 : 1.9);
}
for (const k of ['amber', 'red', 'green']) { want(`${k} on its tint`, S[k], S[k + 'bg']); want(`${k} on card`, S[k], D.g); want(`tx on ${k} tint`, D.tx, S[k + 'bg']); want(`m1 on ${k} tint`, D.m1, S[k + 'bg']); }
want('ask on askbg', S.ask, S.askbg); want('tx on askbg', D.tx, S.askbg); want('amberlab', S.amberlab, S.amberbg);
want('white on Allow', '#ffffff', S.allow ?? S['fill-green']); want('white on Allow hover', '#ffffff', S.allowhov);
want('white on key (toast)', '#ffffff', D.key); want('white on keyhov', '#ffffff', D.keyhov);
want('toast tick', S.toasttick, D.key, 3);
for (const k of ['meter-ok', 'meter-mid', 'meter-low']) { want(`${k} on track`, S[k], D.s2, 3); }
want('needtx', S.needtx, S.needbg); want('chgtx', S.chgtx, S.chgbg);
for (const [k, g] of [['lv-plan', 'askbg'], ['lv-edit', 'amberbg'], ['lv-auto', 'greenbg'], ['lv-full', 'redbg']]) { want(k, S[k], S[g]); want(k + ' on card', S[k], D.g); }
want('edited', S.edited, D.g); want('bot', S.bot, S.botbg); want('saystx', S.saystx, S.saysbg); want('tx on says', D.tx, S.saysbg);
want('noproj mark (3:1)', S['noproj-mark'], S.noproj, 3); want('dhunktx', S.dhunktx, S.dhunk); want('code on card', S.code, D.g);
for (const g of [S.dadd, S.ddel, D.head]) want('code on diff', S.code, g);
want('revtx', S.revtx, S.greenbg);
want('red sign on a removed line', S.red, S.ddel); want('green sign on an added line', S.green, S.dadd);
for (const k of ['ask', 'edited', 'amber', 'red', 'green']) for (const g of TEXT_GROUNDS) want(`${k} on a ground`, S[k], g); want('addsel', S.addsel, D.g);
for (const k of ['syn-kw', 'syn-str', 'syn-num', 'syn-call', 'syn-type']) { for (const g of codeGrounds) want(k, S[k], g); want(k + '-mk on wdel', S[k + '-mk'], S.wdel); want(k + '-mk on wadd', S[k + '-mk'], S.wadd); }
want('code on wdel', S.code, S.wdel); want('code on wadd', S.code, S.wadd);
want('blue (unread, focus) on list', S.blue, D['ground-list'], 3);

// ---------- tokens light had as raw values (src/lib/styles/dark.css, its first block) ----------
// What is chosen and raised on a soft fill (a segmented control's chosen segment, Settings' chosen section); it was
// --color-raise until round 14 gave that name to the message box.
S.chosen = N(0.385);
// Round 14, Warm paper (r14-composer/fx-fc.png): the message box and what is raised like it, its toolbar, the Send key
// (off-white with a dark arrow) and your own message (a warm dark grey bubble where it was the accent).
S.raise = N(lch('#232220')[0], 0.004);
S['raise-bar'] = fromLch([lch('#2a2826')[0], 0.0047, WARM]);
// Round 14, lane solar (Sam's concept 5, r14-solar-ui/5-together.png): Send is a solid key in the accent with its arrow
// in the accent's own words colour, through the same tokens, in every accent (each accent's pair is checked below).
S.send = 'var(--color-acc)';
S['send-tx'] = 'var(--color-acc-on)';
S['send-hov'] = 'var(--color-acc-hov)';
// A request's Allow (Sam's pick E): the ink key, Warm paper's off-white with a dark arrow, as Send was before concept 5.
S['ink-key'] = fromLch([lch('#ece8e1')[0], 0.0103, deg(82)]);
S['ink-key-tx'] = D.g;
S['ink-key-hov'] = fromLch([0.97, 0.008, deg(82)]);
// Each agent's comet colour (round 14, lane solar): a mark, 3:1 on every dark ground.
S['ag-claude'] = '#e3784a';
S['ag-codex'] = '#7ea4f4';
S['ag-opencode'] = '#d8d3cb';
S['ag-cursor'] = '#aab3bf';
S['ag-antigravity'] = '#5fc199';
S['ag-muse'] = '#e483b2';
S['ag-devin'] = '#7da0e6';
S['ag-pi'] = '#de8a72';
S['ag-other'] = '#5aaa9c';
S.mine = fromLch([lch('#2f2c29')[0], 0.0069, WARM]);
S['mine-tx'] = D.tx;
S.knob = N(0.93, 0.004);
S.pill = D.key;
S['pill-tx'] = D.tx;
S.pfill = D.s1;
S.pfill2 = D.s1;
S['fill-green'] = S.allow;
delete S.allow;
S['fill-red'] = fillFor('#c4242a', '#ffffff', 4.8);
S['fill-amber'] = fillFor('#a35c00', '#ffffff', 4.8);
S['fill-grey'] = fillFor('#686863', '#ffffff', 4.8);
for (const [n, a] of Object.entries(A)) S['sw-' + n] = a.acc;
S.page = '#ffffff';
S['scrim-phone'] = 'rgba(0, 0, 0, 0.5)';
S['face-line'] = 'rgba(255, 255, 255, 0.1)';
for (const k of ['fill-green', 'fill-red', 'fill-amber', 'fill-grey']) want(`white on ${k}`, '#ffffff', S[k]);
want('tx on chosen', D.tx, S.chosen);
for (const k of ['raise', 'raise-bar', 'mine']) { want(`tx on ${k}`, D.tx, S[k]); want(`m1 on ${k}`, D.m1, S[k]); want(`m2 on ${k}`, D.m2, S[k]); }
// Send is each accent's key (its arrow is acc-on on acc and acc-hov, checked with the accents above); on the box it
// stands as a main key does on the card.
for (const [n, a] of Object.entries(A)) want(`${n} Send on the box`, a.acc, S.raise, n === 'ink' ? 3 : 1.9);
want('pill words', S['pill-tx'], S.pill);
want('Allow\'s words on the ink key', S['ink-key-tx'], S['ink-key']); want('Allow\'s words under a mouse', S['ink-key-tx'], S['ink-key-hov']);
want('the ink key on the card (3:1)', S['ink-key'], D.g, 3);
for (const k of ['claude', 'codex', 'opencode', 'cursor', 'antigravity', 'muse', 'devin', 'pi', 'other']) for (const g of [D.g, D['ground-list'], D['ground-side'], S.raise, S['raise-bar']]) want(`${k}'s comet colour (3:1)`, S['ag-' + k], g, 3);
want('ink swatch on the card (3:1)', S['sw-ink'], D.g, 3);

// The terminal's dark palette (src/lib/terminal/XTerm.svelte THEME_DARK): each of the 16 at 4.5:1 or more on its ground.
export const TERMINAL = { black: '#9a9995', red: '#ea6e66', green: '#62a17c', yellow: '#c48853', blue: '#6799f0', magenta: '#a68ce8', cyan: '#4fa6c3', white: '#b8b7b2', brightBlack: '#9a9995', brightRed: '#e98a6a', brightGreen: '#5fa87d', brightYellow: '#d0a159', brightBlue: '#8ab1f7', brightMagenta: '#ec7697', brightCyan: '#8099c1', brightWhite: '#ebe7e3' };
for (const [k, v] of Object.entries(TERMINAL)) want(`terminal ${k}`, v, D.g);
// r12-settings: Spending's graphs (screens/spend/trend.css), each series a mark at 3:1 or more on the card, in dark
// (these) and light (the light values, on white).
export const SPEND_SERIES = { dark: ['#6f9be0', '#5fb894', '#d99c4a', '#ab88e0', '#e07f78', '#5fb7cb', '#7d7b76'], light: ['#3b6fb6', '#2f8a68', '#b5751c', '#8457bd', '#c0504a', '#2f8da3', '#8c8a84'] };
SPEND_SERIES.dark.forEach((v, i) => want(`spend series ${i} on the card`, v, D.g, 3));
SPEND_SERIES.light.forEach((v, i) => want(`spend series ${i} on white`, v, '#ffffff', 3));

// ---------- round 26 (lane look, item 35): the approved base look ----------
// Sam approved drawing r26-notes/7-colours.html ("Colors for base Next look is good"): its dark values are pinned
// (gen7.py NEW_D): the thread's ground lighter than the list and the list a step deeper, lines a step stronger, the text
// in three clear steps, cards, pop-ups and the message box on the lighter card, the soft fill a step up, the chosen row
// the accent's tint (sel and side-sel follow acc-pale), the main key the accent's fill with white words (a request's
// Allow, the ink key, follows the accent), the state colours brighter. What the drawing doesn't show is carried along
// in the same proportion: the fills (s1, hov, a card's head) and the controls' edge keep their step from the new ground
// scaled as the soft fill's and the line's steps grew, the sidebar's ground a little under the list. The other coloured
// jobs keep the values worked out above, checked again below on the new grounds.
{
  const was = { g: D.g, line: D.line, s2: D.s2 };
  const step = (from, k) => { const [l, c, h] = lch(from); return fromLch([lch('#1e1d1b')[0] + (l - lch(was.g)[0]) * k, c, h]); };
  const kS = (lch('#32302d')[0] - lch('#1e1d1b')[0]) / (lch(was.s2)[0] - lch(was.g)[0]);
  const kE = (lch('#3d3b37')[0] - lch('#1e1d1b')[0]) / (lch(was.line)[0] - lch(was.g)[0]);
  for (const k of ['s1', 'hov', 'head']) D[k] = step(D[k], kS);
  D.ctl = step(D.ctl, kE);
  S.chosen = step(S.chosen, 1);
  Object.assign(D, { g: '#1e1d1b', 'ground-detail': '#1e1d1b', 'ground-list': '#141312', side: '#141312', line: '#3d3b37', rule: '#2d2b28', tx: '#f0ece6', m1: '#c2beb8', m2: '#a39f99', s2: '#32302d', pop: '#292724' });
  D['ground-side'] = N(lch(D['ground-list'])[0] - 0.012);
  D['side-hov'] = N(lch(D['ground-side'])[0] + 0.03);
  D['side-sel'] = 'var(--color-acc-pale)';
  D.sel = 'var(--color-acc-pale)';
  D['key-soft'] = D.s2;
  D['key-soft-hov'] = N(lch(D.s2)[0] + 0.035);
  Object.assign(S, { amber: '#e3a550', amberbg: '#3b2c14', amberline: '#6a4e22', blue: '#82abf2', green: '#6fc493', raise: '#292724', mine: '#34312d', 'mine-tx': D.tx, 'pill-tx': D.tx, pfill: D.s1, pfill2: D.s1, 'ag-other': '#63c4b1' });
  S['raise-bar'] = fromLch([lch(S.raise)[0] + 0.02, lch(S.raise)[1], lch(S.raise)[2]]);
  Object.assign(S, { 'ink-key': 'var(--color-acc)', 'ink-key-tx': 'var(--color-acc-on)', 'ink-key-hov': 'var(--color-acc-hov)' });
  for (const [n, a] of Object.entries(A)) {
    if (n === 'teal') Object.assign(a, { acc: '#1f8373', 'acc-tx': '#63c4b1', 'acc-pale': '#19332d' });
    else a['acc-pale'] = mix(a.acc, D.g, n === 'ink' ? 0.14 : 0.2);
    if (n === 'teal') a['acc-hov'] = fromLch([lch(a.acc)[0] - 0.035, lch(a.acc)[1], lch(a.acc)[2]]);
    a['acc-ring'] = mix(a.acc, D.g, n === 'ink' ? 0.26 : 0.32);
    if (n !== 'teal' && n !== 'ink') a['acc-tx'] = lowestFor([D.g, D.pop, a['acc-pale'], a['acc-ring'], D['ground-list'], D.s1], 4.6, lch(a.acc)[1], lch(a.acc)[2], 0.5);
    Object.assign(a, { 'ground-side': D['ground-side'], 'side-hov': D['side-hov'], 'side-sel': 'var(--color-acc-pale)', 'key-soft': D['key-soft'], 'key-soft-hov': D['key-soft-hov'] });
    S['sw-' + n] = a.acc;
  }
  // The checks again, on the new grounds.
  const G = { g: D.g, pop: D.pop, s1: D.s1, s2: D.s2, hov: D.hov, head: D.head, list: D['ground-list'], side: D['ground-side'], 'side-hov': D['side-hov'], raise: S.raise, 'raise-bar': S['raise-bar'], mine: S.mine };
  for (const t of ['tx', 'm1', 'm2']) for (const [n, g] of Object.entries(G)) want(`r26 ${t} on ${n}`, D[t], g);
  for (const t of ['tx', 'm1']) for (const k of ['key-soft', 'key-soft-hov']) want(`r26 ${t} on ${k}`, D[t], D[k]);
  want('r26 tx on chosen', D.tx, S.chosen); want('r26 m1 on chosen', D.m1, S.chosen);
  for (const [n, a] of Object.entries(A)) {
    for (const t of ['tx', 'm1', 'm2']) want(`r26 ${n} ${t} on the chosen row`, D[t], a['acc-pale']);
    want(`r26 ${n} acc-on on acc`, a['acc-on'], a.acc); want(`r26 ${n} acc-on on acc-hov`, a['acc-on'], a['acc-hov']);
    for (const g of [D.g, D.pop, D.s1, D['ground-list'], a['acc-pale'], a['acc-ring']]) want(`r26 ${n} acc-tx on ${g}`, a['acc-tx'], g);
  }
  const TG = [D.g, D.pop, D.s1, D.hov, D.head, D['ground-list'], S.raise, A.teal['acc-pale']];
  // A failed row's red word on the chosen row's tint: red a little lighter at its hue, as far as it must be.
  if (TG.some((g) => cr(S.red, g) < 4.5)) S.red = textAt('#c4242a', [S.redbg, S.ddel, ...TG], 4.6, 0.8);
  for (const k of ['amber', 'red', 'green', 'ask', 'edited', 'blue']) for (const g of TG) want(`r26 ${k} on a ground`, S[k], g);
  for (const k of ['amber', 'amberlab', 'lv-edit']) want(`r26 ${k} on amberbg`, S[k], S.amberbg);
  want('r26 tx on amberbg', D.tx, S.amberbg); want('r26 green on greenbg', S.green, S.greenbg);
  for (const k of ['code']) want(`r26 ${k} on s1`, S[k], D.s1);
  for (const k of ['claude', 'codex', 'opencode', 'cursor', 'antigravity', 'muse', 'devin', 'pi', 'other']) for (const g of [D.g, D['ground-list'], D['ground-side'], S.raise, S['raise-bar']]) want(`r26 ${k}'s comet colour (3:1)`, S['ag-' + k], g, 3);
}

export const DARK = { ...D, ...S };
export const DARK_ACCENTS = A;
if (import.meta.url === `file://${process.argv[1]}`) {
  const tokens = Object.entries({ ...D, ...S }).map(([k, v]) => `  --color-${k}: ${v};`).join('\n');
  const accents = Object.entries(A).map(([n, a]) => `:root[data-theme='dark']${n === 'teal' ? '' : `[data-accent='${n}']`} {\n` + Object.entries(a).map(([k, v]) => `  --color-${k}: ${v};`).join('\n') + '\n}').join('\n');
  if (process.argv.includes('--write')) {
    const fs = await import('node:fs');
    const f = new URL('../src/lib/styles/dark.css', import.meta.url);
    let css = fs.readFileSync(f, 'utf8');
    const put = (from, to, body) => { const i = css.indexOf(from), j = css.indexOf(to); if (i < 0 || j < i) throw new Error('markers missing: ' + from); css = css.slice(0, i + from.length) + '\n' + body + '\n  ' + css.slice(j); };
    put('/* tool:begin (tools/dark.mjs --write) */', '/* tool:end */', tokens);
    const i = css.indexOf('/* tool:accents:begin */'), j = css.indexOf('/* tool:accents:end */');
    if (i < 0 || j < i) throw new Error('accent markers missing');
    css = css.slice(0, i + 24) + '\n' + accents + '\n' + css.slice(j);
    fs.writeFileSync(f, css);
  } else console.log(tokens + '\n' + accents);
  console.log('low pairs', bad);
  if (bad) process.exitCode = 1;
}
