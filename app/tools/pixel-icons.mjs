// @ts-nocheck
// node tools/pixel-icons.mjs [--sheet <file.html>] : Phosphor's pixel icons (round 16, lane phosphor). Reads
// tools/pixel-icons.json (every icon name Lumen Next draws -> a 9x9 glyph, old Lumen's or one drawn for Next) and
// writes src/lib/phosphor/pixel-icons.ts: each name's glyph as one SVG path in a 9 by 9 box, a run of squares per row.
// It fails if any icon name in the app's tables (ui/icons*.ts and the tables that load on a click, media/icons-media.ts)
// has no glyph. `--sheet` also draws every glyph beside its name, for looking at by eye.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const src = JSON.parse(fs.readFileSync(path.join(root, 'tools/pixel-icons.json'), 'utf8'));
const glyph = (k) => src.new[k] ?? src.old[k];

/** A glyph's rows as one path: a rectangle for each run of lit squares. */
export function pathOf(rows) {
  let d = '';
  rows.forEach((r, y) => {
    for (let x = 0; x < 9; ) {
      if (r[x] !== '#') { x++; continue; }
      let n = 0;
      while (x + n < 9 && r[x + n] === '#') n++;
      d += `M${x} ${y}h${n}v1h-${n}z`;
      x += n;
    }
  });
  return d;
}

/** Every icon name the app's tables carry (the same tables tools/icons.mjs writes), and the viewer's own. */
export function appNames() {
  const files = ['ui/icons.ts', 'ui/icons-more.ts', 'ui/icons-proj.ts', 'tools/icons-tools.ts', 'screens/settings/icons-health.ts', 'screens/settings/icons-setup.ts', 'screens/settings/icons-r9.ts', 'screens/settings/icons-r5.ts', 'cloud/icons-cloud.ts', 'voice/icons-voice.ts', 'markdown/icons-visual.ts', 'screens/git/icons.ts'];
  const names = new Set();
  for (const f of files) for (const m of fs.readFileSync(path.join(root, 'src/lib', f), 'utf8').matchAll(/^ {2}'?([a-z0-9-]+)'?: ['"<]/gm)) names.add(m[1]);
  for (const m of fs.readFileSync(path.join(root, 'src/lib/media/icons-media.ts'), 'utf8').matchAll(/^ {2}'?([a-z0-9-]+)'?:/gm)) names.add('media:' + m[1]);
  return [...names].sort();
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const names = appNames();
  const missing = names.filter((n) => !src.map[n] || !glyph(src.map[n]));
  if (missing.length) { console.error('no glyph for', missing.join(' ')); process.exit(1); }
  const used = [...new Set(Object.values(src.map))].sort();
  let out = `// Phosphor's pixel icons (round 16, lane phosphor), made by tools/pixel-icons.mjs from tools/pixel-icons.json: do not
// edit by hand. Each glyph is one path in a 9 by 9 box; GLYPH maps every icon name the app draws to its glyph. Loaded
// only when a theme asks for pixel icons (data-look-icons="pixel"; phosphor/look.svelte.ts). The glyphs marked old are
// old Lumen's own (PixelIcons.kt, KeycapMarks.kt); the rest were drawn for Lumen Next on the same grid.
export const PATHS: Record<string, string> = {\n`;
  for (const k of used) out += `  ${JSON.stringify(k)}: ${JSON.stringify(pathOf(glyph(k)))},\n`;
  out += '};\n\nexport const GLYPH: Record<string, string> = {\n';
  for (const [n, k] of Object.entries(src.map).sort()) out += `  ${JSON.stringify(n)}: ${JSON.stringify(k)},\n`;
  out += '};\n';
  fs.writeFileSync(path.join(root, 'src/lib/phosphor/pixel-icons.ts'), out);
  const nNew = used.filter((k) => src.new[k] && !src.keycap.includes(k)).length;
  console.log(`${names.length} names, ${used.length} glyphs (${used.length - nNew} old, ${nNew} new); not in the app's tables: ${Object.keys(src.map).filter((n) => !names.includes(n)).join(' ') || 'none'}`);
  const i = process.argv.indexOf('--sheet');
  if (i > 0) {
    const cell = (k) => `<svg viewBox="0 0 9 9" width="36" height="36" shape-rendering="crispEdges"><path d="${pathOf(glyph(k))}"/></svg>`;
    const rows = Object.entries(src.map).sort().map(([n, k]) => `<div class="c ${src.new[k] && !src.keycap.includes(k) ? 'n' : ''}">${cell(k)}<b>${n}</b><i>${k}${src.new[k] ? (src.keycap.includes(k) ? ' (old keycap)' : ' (new)') : ' (old)'}</i></div>`).join('');
    fs.writeFileSync(process.argv[i + 1], `<!doctype html><meta charset=utf-8><style>body{background:#0B0B09;color:#ECE5D3;font:11px monospace;margin:12px;display:flex;flex-wrap:wrap;gap:6px}.c{width:132px;display:flex;flex-direction:column;align-items:center;padding:6px;border:1px solid #2E2C24}.c.n{border-color:#FFB000}svg{fill:#ECE5D3}b{font-weight:400;margin-top:4px}i{color:#A29B88}</style>${rows}`);
  }
}
