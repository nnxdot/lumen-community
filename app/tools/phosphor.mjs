// @ts-nocheck
// node tools/phosphor.mjs [--write] : the Phosphor theme's colours (round 16, lane phosphor), taken from old Lumen
// (Docs/phosphor.md; Compose/shared/.../ui/Theme.kt and Phosphor.kt), for every token Lumen Next has, in light and
// dark; checks every pair that carries text at 4.5:1 (and the marks at 3:1); with --write puts the theme file at
// src/lib/theme/builtin/phosphor.json (the shared contract's `lumen-theme/1`).
//
// Old Lumen's palette, as it stood: dark is the ground #0B0B09 with warm ink #ECE5D3, muted #A29B88 and #8A8373, cards
// #13130F / #1A1914 / #201F19 and 1-px rules #2E2C24; light is paper #F2EDE0 with ink #1A1814, muted #5A5446 and
// #6E6758, cards #F8F4EA / #EBE5D6 / #E4DDCB and rules #CFC6B0. Amber #FFB000 (light's print ink #B46A00) is the accent;
// amber needs you, red failed, green done, blue is new (Ph in Phosphor.kt: #FF5F56 / #C4251C, #7EE787 / #1A7F37,
// #6CB6FF / #0B5CC4), with amber and green as text on paper deepened to #8F5400 and #16722E (Ph.AmberText,
// Ph.GreenText), teal #30B0C7 / #007394 and lilac #B8A6FF / #6447C9 for what is not a state. Text on an accent fill is
// the ink that stands out more (Phosphor.kt inkOn): the dark ground's #0B0B09 on amber in both modes.
//
// A text colour that misses 4.5:1 on one of its grounds is moved, in its own hue, until it holds (lighter in dark,
// darker in light), and the move is printed; nothing is loosened.
import fs from 'node:fs';

const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
const toHex = (c) => '#' + c.map((v) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, '0')).join('');
const lin = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const lum = (h) => { const [r, g, b] = hex(h).map(lin); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
export const cr = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
/** a laid over b at p (0 = b, 1 = a). */
const mix = (a, b, p) => toHex(hex(a).map((v, i) => v * p + hex(b)[i] * (1 - p)));
const rgba = (h, a) => { const [r, g, b] = hex(h).map((v) => Math.round(v * 255)); return `rgba(${r}, ${g}, ${b}, ${a})`; };

/** Old Lumen's palette (Theme.kt DarkColors / LightColors, Phosphor.kt Ph). */
const P = {
  dark: {
    g: '#0B0B09', card: '#13130F', inner: '#1A1914', pill: '#201F19', line: '#2E2C24', ctl: '#4A463B',
    tx: '#ECE5D3', m1: '#A29B88', m2: '#8A8373',
    acc: '#FFB000', accHov: '#FFC23D', accTx: '#FFB000', on: '#0B0B09',
    amber: '#FFB000', red: '#FF5F56', green: '#7EE787', blue: '#6CB6FF', teal: '#30B0C7', lilac: '#B8A6FF', pink: '#FF6FA3',
    redFill: '#C4251C', greenFill: '#1A7F37', amberFill: '#8F5400', greyFill: '#6E6758',
  },
  light: {
    g: '#F2EDE0', card: '#F8F4EA', inner: '#EBE5D6', pill: '#E4DDCB', line: '#CFC6B0', ctl: '#B3A88F',
    tx: '#1A1814', m1: '#5A5446', m2: '#6E6758',
    acc: '#B46A00', accHov: '#C67A12', accTx: '#8F5400', on: '#0B0B09',
    amber: '#8F5400', red: '#C4251C', green: '#16722E', blue: '#0B5CC4', teal: '#007394', lilac: '#6447C9', pink: '#C0185E',
    redFill: '#C4251C', greenFill: '#1A7F37', amberFill: '#8F5400', greyFill: '#6E6758',
  },
};

/** What Next draws that is not Phosphor's to change: each agent's own colour, the accents' swatches,
 *  Spending's series (marks of their own, read from dark.css and app.css as they are today). */
const KEEP = {
  light: {
    'ag-claude': '#c15a2e', 'ag-codex': '#3567d4', 'ag-opencode': '#3a3835', 'ag-cursor': '#5a6370', 'ag-antigravity': '#2f8a66', 'ag-muse': '#b0457a', 'ag-devin': '#2f62b8', 'ag-pi': '#a5513e',
    'sw-teal': '#0f6b5f', 'sw-blue': '#2459b8', 'sw-plum': '#7a3e8e', 'sw-orange': '#b8501f', 'sw-ink': '#1d1d1c',
    sp0: '#3b6fb6', sp1: '#2f8a68', sp2: '#b5751c', sp3: '#8457bd', sp4: '#c0504a', sp5: '#2f8da3', spr: '#8c8a84',
    // r24-usage: each agent kind's colour in Spending and the usage bars (lib/agent-colour.ts), as Next has them.
    'sp-claude': 'var(--color-ag-claude)', 'sp-codex': 'var(--color-ag-codex)', 'sp-antigravity': 'var(--color-ag-antigravity)', 'sp-muse': 'var(--color-ag-muse)',
    'sp-opencode': '#7a4fc4', 'sp-cursor': '#18809a', 'sp-devin': '#6f7d16', 'sp-pi': '#a87610', 'sp-demo': '#5e6a7c', 'sp-other': '#b03a52',
  },
  dark: {
    'ag-claude': '#e3784a', 'ag-codex': '#7ea4f4', 'ag-opencode': '#d8d3cb', 'ag-cursor': '#aab3bf', 'ag-antigravity': '#5fc199', 'ag-muse': '#e483b2', 'ag-devin': '#7da0e6', 'ag-pi': '#de8a72',
    'sw-teal': '#21776a', 'sw-blue': '#3167c8', 'sw-plum': '#8f53a4', 'sw-orange': '#b24b18', 'sw-ink': '#d3d0ce',
    sp0: '#6f9be0', sp1: '#5fb894', sp2: '#d99c4a', sp3: '#ab88e0', sp4: '#e07f78', sp5: '#5fb7cb', spr: '#7d7b76',
    'sp-claude': 'var(--color-ag-claude)', 'sp-codex': 'var(--color-ag-codex)', 'sp-antigravity': 'var(--color-ag-antigravity)', 'sp-muse': 'var(--color-ag-muse)',
    'sp-opencode': '#a98be6', 'sp-cursor': '#5ab9d0', 'sp-devin': '#a8bb4c', 'sp-pi': '#dcae4a', 'sp-demo': '#9aa6b8', 'sp-other': '#e07a8e',
  },
};

function tokens(mode) {
  const p = P[mode], dark = mode === 'dark';
  const tint = (c, a = dark ? 0.13 : 0.11) => mix(c, p.g, a);
  const edge = (c) => mix(c, p.g, dark ? 0.38 : 0.34);
  const T = {};
  // The grounds: one ground everywhere; panes are told apart by 1-px rules, not by fills.
  for (const k of ['g', 'ground-detail', 'ground-list', 'ground-side', 'side', 'head']) T[k] = p.g;
  T.s1 = p.card; T.s2 = p.inner; T.hov = p.card; T.sel = p.inner; T['side-hov'] = p.card; T['side-sel'] = p.inner;
  T.rule = p.line; T.line = p.line; T.ctl = p.ctl;
  T.pop = p.card; T.chosen = p.pill; T.raise = p.card; T['raise-bar'] = p.card; T['raise-line'] = p.line;
  T.tx = p.tx; T.m1 = p.m1; T.m2 = p.m2; T.code = p.tx; T.mark = p.tx; T.noproj = dark ? '#24221C' : p.inner; T['noproj-mark'] = dark ? '#8E8777' : '#7A7363'; T.typing = p.m2; T.bar = p.m1;
  // Keys: ruled in Phosphor's own styles; the filled ones are ink (light) or a raised step (dark), as Next's were.
  T.key = dark ? p.line : p.tx; T.keyhov = dark ? '#3A372D' : '#000000';
  T['key-soft'] = p.inner; T['key-soft-hov'] = p.pill;
  T.knob = p.tx; T['knob-on'] = p.on;
  T.pill = dark ? p.pill : p.tx; T['pill-tx'] = dark ? p.tx : p.g;
  T.pfill = p.card; T.pfill2 = p.inner;
  T.mine = p.card; T['mine-tx'] = p.tx;
  T.page = '#ffffff';
  T['face-line'] = dark ? 'rgba(236, 229, 211, 0.12)' : 'rgba(26, 24, 20, 0.1)';
  T.scrim = dark ? 'rgba(0, 0, 0, 0.55)' : 'rgba(26, 24, 20, 0.16)';
  T['scrim-dialog'] = dark ? 'rgba(0, 0, 0, 0.6)' : 'rgba(26, 24, 20, 0.28)';
  T['scrim-new'] = T['scrim-dialog'];
  T['scrim-phone'] = dark ? 'rgba(0, 0, 0, 0.6)' : 'rgba(26, 24, 20, 0.24)';
  // The accent: amber, its fill carrying the dark ground's ink.
  T.acc = p.acc; T['acc-hov'] = p.accHov; T['acc-on'] = p.on; T['acc-tx'] = p.accTx;
  T['acc-ring'] = mix(p.acc, p.g, dark ? 0.3 : 0.28); T['acc-pale'] = tint(p.acc);
  T.send = p.acc; T['send-hov'] = p.accHov; T['send-tx'] = p.on;
  // r27 gate: the work colour is a text colour (the working line's words), so it is the accent's text ink, held to 4.5:1
  // as acc-tx is (light's print amber #B46A00 was about 3:1 on paper).
  T.work = p.accTx;
  T['ink-key'] = p.acc; T['ink-key-hov'] = p.accHov; T['ink-key-tx'] = p.on;
  T['ag-other'] = p.accTx;
  // The states.
  T.amber = p.amber; T.amberbg = tint(p.amber); T.amberline = edge(p.amber); T.amberlab = p.amber;
  T.red = p.red; T.redbg = tint(p.red); T.redline = edge(p.red); T.denyline = edge(p.red); T.badline = rgba(p.red, 0.1);
  T['key-red'] = tint(p.red); T['key-red-hov'] = tint(p.red, dark ? 0.2 : 0.17);
  T.green = p.green; T.greenbg = tint(p.green); T.greenline = edge(p.green); T.revtx = p.green; T.addsel = p.green; T.toasttick = p.green;
  T.allowhov = dark ? mix(p.green, p.g, 0.8) : '#12602A';
  T.blue = p.blue; T.ask = p.blue; T.askbg = tint(p.blue); T.askline = edge(p.blue);
  T['dot-on'] = p.green; T['dot-off'] = p.ctl;
  T['meter-ok'] = p.green; T['meter-mid'] = p.amber; T['meter-low'] = p.red;
  T.needbg = mix(p.amber, p.g, dark ? 0.26 : 0.3); T.needtx = dark ? '#FFD27A' : '#4A2B00';
  T.chgbg = mix(p.green, p.g, dark ? 0.22 : 0.26); T.chgtx = dark ? '#B4F2BC' : '#0B3F19';
  T['lv-plan'] = p.blue; T['lv-edit'] = p.amber; T['lv-auto'] = p.green; T['lv-full'] = p.red;
  T.edited = p.lilac; T.bot = p.lilac; T.botbg = tint(p.lilac); T.saysedge = p.lilac; T.saystx = p.lilac; T.saysbg = tint(p.lilac, dark ? 0.08 : 0.07);
  T.dadd = tint(p.green, dark ? 0.1 : 0.12); T.ddel = tint(p.red, dark ? 0.1 : 0.1); T.dhunk = tint(p.blue, dark ? 0.08 : 0.07); T.dhunktx = p.blue;
  T.wdel = mix(p.red, p.g, dark ? 0.3 : 0.26); T.wadd = mix(p.green, p.g, dark ? 0.26 : 0.3);
  T['syn-kw'] = p.lilac; T['syn-str'] = p.amber; T['syn-num'] = p.pink; T['syn-call'] = p.blue; T['syn-type'] = p.teal;
  for (const k of ['kw', 'str', 'num', 'call', 'type']) T[`syn-${k}-mk`] = mix(T[`syn-${k}`], p.tx, 0.5);
  T['fill-green'] = p.greenFill; T['fill-red'] = p.redFill; T['fill-amber'] = p.amberFill; T['fill-grey'] = p.greyFill;
  // The window's material (round 12, lane mica): Phosphor has no glass, so every one is plain ground.
  for (const k of ['ground-list-mat', 'ground-side-mat', 'ground-detail-mat', 'bar-mat']) T[k] = p.g;
  for (const k of ['frost-mat', 'frost-s1-mat', 'comp-mat', 'side-hov-mat']) T[k] = p.card;
  T['side-sel-mat'] = p.inner; T['rule-mat'] = p.line; T['m2-mat'] = p.m2;
  T['amber-mat'] = p.amber; T['blue-mat'] = p.blue; T['green-mat'] = p.green; T['add-mat'] = p.green;
  Object.assign(T, KEEP[mode]);
  return T;
}

/** The pairs that carry text: [text token, [ground tokens], floor]. */
const PAIRS = [
  ...['tx', 'm1', 'm2'].map((t) => [t, ['g', 's1', 's2', 'hov', 'sel', 'pop', 'raise', 'raise-bar', 'mine', 'chosen', 'side-hov', 'side-sel', 'pfill', 'pfill2', 'key-soft'], 4.5]),
  ['code', ['g', 's1', 's2'], 4.5], ['mine-tx', ['mine'], 4.5], ['pill-tx', ['pill'], 4.5],
  ['acc-tx', ['g', 's1', 's2', 'acc-pale', 'pop'], 4.5], ['work', ['g', 's1', 's2'], 4.5], ['acc-on', ['acc', 'acc-hov'], 4.5], ['send-tx', ['send', 'send-hov'], 4.5], ['ink-key-tx', ['ink-key', 'ink-key-hov'], 4.5],
  ['amber', ['g', 's1', 'amberbg'], 4.5], ['amberlab', ['amberbg'], 4.5], ['red', ['g', 's1', 'redbg', 'key-red', 'key-red-hov'], 4.5], ['green', ['g', 's1', 'greenbg'], 4.5], ['blue', ['g', 's1'], 4.5],
  ['ask', ['g', 's1', 'askbg'], 4.5], ['needtx', ['needbg'], 4.5], ['chgtx', ['chgbg'], 4.5], ['revtx', ['greenbg', 'dadd'], 4.5],
  // Round 16, lane join: each level's ink on its own ground too, as the engine checks (theme.rs CONTRAST_PAIRS).
  ...[['lv-plan', 'askbg'], ['lv-edit', 'amberbg'], ['lv-auto', 'greenbg'], ['lv-full', 'redbg']].map(([t, own]) => [t, ['g', 's1', 'pop', own], 4.5]),
  ['bot', ['botbg', 'g'], 4.5], ['saystx', ['saysbg', 'g'], 4.5], ['edited', ['g', 's1'], 4.5], ['dhunktx', ['dhunk'], 4.5],
  ...['kw', 'str', 'num', 'call', 'type'].map((k) => [`syn-${k}`, ['g', 's1', 's2', 'dadd', 'ddel'], 4.5]),
  ...['kw', 'str', 'num', 'call', 'type'].map((k) => [`syn-${k}-mk`, ['wdel', 'wadd'], 4.5]),
  ['tx', ['dadd', 'ddel', 'dhunk', 'wdel', 'wadd', 'amberbg', 'redbg', 'greenbg', 'askbg', 'botbg', 'saysbg', 'needbg', 'chgbg'], 4.5],
];
const WHITE_ON = ['fill-green', 'fill-red', 'fill-amber', 'fill-grey'];
/** Marks at 3:1 on the ground: the accent, the states' dots. */
const MARKS = [['acc', ['g', 's1']], ['dot-on', ['g']], ['meter-ok', ['g']], ['meter-mid', ['g']], ['meter-low', ['g']], ['knob', ['g']], ['saysedge', ['g']]];

/** Moves `c` in its own hue (toward white or black) until it holds `floor` on every ground. */
function hold(c, grounds, floor, dark) {
  let v = c;
  for (let i = 0; i < 100 && grounds.some((g) => cr(v, g) < floor); i++) v = mix(dark ? '#ffffff' : '#000000', v, 0.03);
  return v;
}

export function build() {
  const out = {}, moved = [], bad = [];
  for (const mode of ['light', 'dark']) {
    const T = tokens(mode), dark = mode === 'dark';
    for (const [t, gs, floor] of PAIRS) {
      const grounds = gs.map((g) => T[g]);
      const v = hold(T[t], grounds, floor, dark);
      if (v !== T[t]) { moved.push(`${mode} ${t}: ${T[t]} -> ${v}`); T[t] = v; }
    }
    for (const [t, gs, floor] of PAIRS) for (const g of gs) if (cr(T[t], T[g]) < floor) bad.push(`${mode} ${t} on ${g} ${cr(T[t], T[g]).toFixed(2)}`);
    for (const f of WHITE_ON) if (cr('#ffffff', T[f]) < 4.5) bad.push(`${mode} white on ${f} ${cr('#ffffff', T[f]).toFixed(2)}`);
    for (const [t, gs] of MARKS) for (const g of gs) if (cr(T[t], T[g]) < 3) bad.push(`${mode} mark ${t} on ${g} ${cr(T[t], T[g]).toFixed(2)}`);
    out[mode] = T;
  }
  return { modes: out, moved, bad };
}

export const THEME = (modes) => ({
  format: 'lumen-theme/1',
  id: 'phosphor',
  name: 'Phosphor',
  by: 'lumen',
  modes,
  fonts: { body: 'JetBrains Mono', mono: 'JetBrains Mono', title: 'Silkscreen', titleCase: 'upper' },
  shape: { radius: 0 },
  density: 'normal',
  rules: 'hairline',
  icons: 'pixel',
  material: 'oil',
  motion: 'dissolve',
  background: null,
  // Round 26 (lane look, item 42): the oil's strip under a working row is drawn in the line's own hooks, 4 px, square.
  work: { line: { thickness: 4, shape: 'square' } },
});

if (import.meta.url === `file://${process.argv[1]}`) {
  const { modes, moved, bad } = build();
  for (const m of moved) console.log('moved', m);
  console.log('tokens', Object.keys(modes.light).length, 'low pairs', bad.length);
  for (const b of bad) console.log('LOW', b);
  if (process.argv.includes('--write')) {
    const f = new URL('../src/lib/theme/builtin/phosphor.json', import.meta.url);
    fs.mkdirSync(new URL('.', f), { recursive: true });
    fs.writeFileSync(f, JSON.stringify(THEME(modes), null, 2) + '\n');
    console.log('wrote', f.pathname);
  }
  if (bad.length) process.exitCode = 1;
}
