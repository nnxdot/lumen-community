// node tools/licences.mjs : the list About's Licences shows (SHELL-43), written to
// src/lib/screens/settings/licence-list.json. Run it after a dependency changes, on a machine with node_modules and
// cargo (never on the owner's Mac), and commit what it writes.
//
// What it lists, and how it knows each part ships:
//   Fonts and icons  the typefaces in src/lib/fonts (Figtree, JetBrains Mono, Silkscreen), Solar's icons, Lucide's (the project tiles' marks), and the agents' marks (static/agents/NOTICE).
//   The app's        every npm package whose code is in the app's own build (LUMEN_SHELL=tauri), read from the
//   libraries        modules the bundler really put in the client's chunks, so a tool used only to build or test is
//                    not listed; plus Tailwind CSS, whose base styles are in the stylesheet. Each one's licence and
//                    page from its own package.json (the versions are package-lock.json's).
//   The engine's     every crate the engine (lumen-engine) and the app's shell (lumen-next) depend on as a normal
//   and the shell's  dependency, on any platform, from `cargo metadata` over Cargo.lock: build-only and test-only
//   libraries        crates are left out. Lumen Next's own crates are left out.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const APP = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const NEXT = path.dirname(APP);
const OUT = path.join(APP, 'src/lib/screens/settings/licence-list.json');

// ---------- the app's libraries: what the bundler put in the client's chunks ----------
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'lumen-lic-'));
const seen = path.join(tmp, 'modules.json');
const cfg = path.join(APP, '.lic.vite.config.ts');
fs.writeFileSync(
  cfg,
  `import base from './vite.config.ts';
import fs from 'node:fs';
const ids = new Set();
base.plugins.push({
  name: 'lumen-licences',
  generateBundle(o, bundle) {
    if (!/client/.test(String(o.dir ?? ''))) return;
    for (const c of Object.values(bundle)) if (c.type === 'chunk') for (const id of (c.moduleIds ?? Object.keys(c.modules ?? {}))) ids.add(id);
  },
  closeBundle() { fs.writeFileSync(${JSON.stringify(seen)}, JSON.stringify([...ids])); },
});
export default base;
`,
);
try {
  execFileSync('npx', ['vite', 'build', '--config', cfg, '--logLevel', 'warn'], { cwd: APP, stdio: 'inherit', env: { ...process.env, LUMEN_SHELL: 'tauri' } });
} finally {
  fs.rmSync(cfg, { force: true });
}
const ids = JSON.parse(fs.readFileSync(seen, 'utf8'));
const pkgs = new Map();
for (const id of ids) {
  const m = /node_modules\/((?:@[^/]+\/)?[^/]+)\//.exec(id.replace(/\\/g, '/'));
  if (m) pkgs.set(m[1], true);
}
const page = (p) => {
  const r = typeof p.repository === 'string' ? p.repository : p.repository?.url;
  const u = p.homepage || r || '';
  return u.replace(/^git\+/, '').replace(/^git:\/\//, 'https://').replace(/\.git$/, '').replace(/^github:/, 'https://github.com/') || undefined;
};
/** A package that names no licence in its package.json: the first line of its LICENSE file, where it is a known one. */
const fromFile = (dir) => {
  const f = fs.readdirSync(dir).find((x) => /^licen[cs]e/i.test(x));
  const first = f ? fs.readFileSync(path.join(dir, f), 'utf8').trim().split('\n')[0] : '';
  return /^MIT License/i.test(first) ? 'MIT' : /^ISC License/i.test(first) ? 'ISC' : /Apache License/i.test(first) ? 'Apache-2.0' : '';
};
const app = [];
for (const name of [...pkgs.keys(), 'tailwindcss']) {
  const f = path.join(APP, 'node_modules', name, 'package.json');
  if (!fs.existsSync(f)) continue;
  const p = JSON.parse(fs.readFileSync(f, 'utf8'));
  app.push({ n: name, v: p.version, l: (typeof p.license === 'string' ? p.license : p.license?.type) || fromFile(path.dirname(f)) || 'See its page', u: page(p) });
}

// ---------- the engine's and the shell's crates ----------
const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked'], { cwd: NEXT, maxBuffer: 1 << 28 }).toString());
const byId = new Map(meta.packages.map((p) => [p.id, p]));
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const ours = new Set(meta.workspace_members);
const roots = meta.packages.filter((p) => ours.has(p.id) && (p.name === 'lumen-engine' || p.name === 'lumen-next')).map((p) => p.id);
const keep = new Set();
const go = (id) => {
  for (const d of nodes.get(id)?.deps ?? []) {
    // A normal dependency on some platform; build-only and test-only ones never ship.
    if (!d.dep_kinds.some((k) => k.kind === null)) continue;
    if (keep.has(d.pkg)) continue;
    keep.add(d.pkg);
    go(d.pkg);
  }
};
roots.forEach(go);
const rust = [...keep]
  .filter((id) => !ours.has(id))
  .map((id) => byId.get(id))
  .map((p) => ({ n: p.name, v: p.version, l: p.license || (p.license_file ? 'See its licence file' : 'See its page'), u: p.homepage || p.repository || `https://crates.io/crates/${p.name}` }));

// ---------- fonts and icons ----------
const fonts = [
  { n: 'Figtree', l: 'OFL-1.1', u: 'https://github.com/erikdkennedy/figtree' },
  { n: 'JetBrains Mono', l: 'OFL-1.1', u: 'https://github.com/JetBrains/JetBrainsMono' },
  // Round 16, lane phosphor: the Phosphor theme's titles (src/lib/fonts/silkscreen.ttf, loaded only when a theme uses it).
  { n: 'Silkscreen, by Jason Kottke (The Silkscreen Project Authors)', v: '1.001', l: 'OFL-1.1', u: 'https://github.com/googlefonts/silkscreen' },
  // Round 14, lane solar: every icon is Solar Bold Duotone (CC BY 4.0, which asks for this credit); Lucide is left in
  // the project tiles' own marks only (ui/icons-proj.ts).
  { n: 'Solar icons (Bold Duotone), by 480 Design', v: '1.2.16', l: 'CC-BY-4.0', u: 'https://www.figma.com/community/file/1166831539721848736' },
  { n: "Lucide icons (the project tiles' marks)", v: '0.460.0', l: 'ISC', u: 'https://lucide.dev' },
  { n: "The agents' marks (each its company's own), from @lobehub/icons-static-svg", v: '1.106.0', l: 'MIT', u: 'https://github.com/lobehub/lobe-icons' },
  // Round 18, lane themeshare: the icon sets the engine carries whole (crates/lumen-engine/iconsets/, app/tools/iconsets/build.mjs),
  // and the Google Fonts a theme may name.
  {n: "Lucide icons, by Lucide Contributors (a theme's icon set; from @iconify-json/lucide)", v: "1.2.163", l: "ISC", u: "https://github.com/lucide-icons/lucide"},
  {n: "Tabler Icons icons, by Paweł Kuna (a theme's icon set; from @iconify-json/tabler)", v: "1.2.49", l: "MIT", u: "https://github.com/tabler/tabler-icons"},
  {n: "Phosphor Icons icons, by Phosphor Icons (a theme's icon set; from @iconify-json/ph)", v: "1.2.2", l: "MIT", u: "https://github.com/phosphor-icons/core"},
  {n: "Material Design Icons icons, by Pictogrammers (a theme's icon set; from @iconify-json/mdi)", v: "1.2.3", l: "Apache-2.0", u: "https://github.com/Templarian/MaterialDesign"},
  {n: "Bootstrap Icons icons, by The Bootstrap Authors (a theme's icon set; from @iconify-json/bi)", v: "1.2.7", l: "MIT", u: "https://github.com/twbs/icons"},
  {n: "Material Symbols icons, by Google (a theme's icon set; from @iconify-json/material-symbols)", v: "1.2.101", l: "Apache-2.0", u: "https://github.com/google/material-design-icons"},
  {n: "Google Fonts families a theme names (each by its designers; fetched by the engine when a theme uses one; the theme's credits name each)", l: "OFL-1.1", u: "https://fonts.google.com"},
  // Round 16, lane background: the one picture shipped for the dither background (src/lib/dots/lake.jpg, made smaller).
  { n: '“Lake Mountain Landscape” by Bonnie Moreland (the Lake background), via Wikimedia Commons', l: 'CC0-1.0', u: 'https://commons.wikimedia.org/wiki/File:Lake_Mountain_Landscape.jpg' },
  // Round 28, lane computer (item 117): the program carried beside the engine for using this computer
  // (app/tools/fetch-cua-driver.mjs pins its version).
  { n: 'Cua Driver, by Cua AI, Inc. (the part that sees and clicks when agents use this computer; carried beside the engine)', v: '0.73.4', l: 'MIT', u: 'https://github.com/trycua/cua/tree/main/libs/cua-driver' },
];

const by = (a, b) => a.n.localeCompare(b.n) || String(a.v).localeCompare(String(b.v));
const out = { made: new Date().toISOString().slice(0, 10), groups: [{ id: 'fonts', items: fonts }, { id: 'app', items: app.sort(by) }, { id: 'rust', items: rust.sort(by) }] };
fs.writeFileSync(OUT, JSON.stringify(out) + '\n');
fs.rmSync(tmp, { recursive: true, force: true });
console.log(`licence-list.json: ${fonts.length} fonts and icons, ${app.length} npm packages, ${rust.length} crates`);
