// Themes in the MockEngine (docs/THEMES.md): theme.list, get, save, delete, restore, use and report, as lumen-engine
// does them: checked with the same checks (lib/theme/format.ts), each save a new version (the last 50 kept), built-in
// themes never written, the default kept in the settings and sent as a settings event. Loaded the first time a theme
// method is called. `?themes=agent` starts with one theme an agent made (for the pictures and the checker).
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { Theme, ThemeKept } from '../../protocol/types-themes';
import { normal, THEME_DEFAULT } from '../../theme/look';
import { settingsOf } from './settings';
import type { World } from './world';

interface Inside {
  w: World;
  opts: { client: boolean };
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
}

const files = import.meta.glob('../../theme/builtin/*.json', { eager: true, import: 'default' }) as Record<string, Theme>;
const BUILTIN: ThemeKept[] = Object.values(files).map((t) => ({ theme: normal(t), version: 1, savedAt: 0, savedBy: 'lumen', builtin: true }));
const builtin = (id: string) => BUILTIN.find((k) => k.theme.id === id);

interface Book {
  list: Map<string, ThemeKept[]>;
  reports: { id: string; version: number; problems: string[] }[];
}
const books = new WeakMap<World, Book>();
const bad = (m: string) => new EngineError('bad-request', m);

function bookOf(w: World): Book {
  let b = books.get(w);
  if (!b) {
    b = { list: new Map(), reports: [] };
    books.set(w, b);
    const q = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('themes') : null;
    // The worst case: forty themes, some with names as long as a name may be.
    if (q === 'many') {
      for (let i = 0; i < 40; i++) {
        const long = i % 3 === 0;
        const id = `t${i}`;
        const name = long ? `A theme an agent made for the late-night review sessions ${i}`.slice(0, 60) : `Theme ${i}`;
        const t: Theme = { ...structuredClone(builtin(THEME_DEFAULT)!.theme), id, name, by: i % 2 ? 'agent' : 'person', modes: { light: {}, dark: {} }, shape: { radius: (i % 3) / 2 } };
        b.list.set(id, [{ theme: t, version: 1 + (i % 4), savedAt: Date.now() - i * 60_000, savedBy: t.by }]);
      }
    }
    // Round 23 (lane themes): a theme kept from before today's checks, whose light Allow green is too pale for the white
    // words on it (on-fill on fill-green): each device refuses it as it would be shown, with the notice and the reset key.
    if (q === 'stale') {
      const t: Theme = { ...structuredClone(builtin(THEME_DEFAULT)!.theme), id: 'meadow', name: 'Meadow', by: 'person', modes: { light: { 'fill-green': '#9fdcb4' }, dark: {} } };
      b.list.set('meadow', [{ theme: t, version: 1, savedAt: Date.now() - 86_400_000, savedBy: 'person' }]);
    }
    if (q === 'agent') {
      const t: Theme = { ...structuredClone(builtin(THEME_DEFAULT)!.theme), id: 'harbour', name: 'Harbour', by: 'agent', modes: { light: { acc: '#2459b8', 'acc-hov': '#0e44a1', 'acc-tx': '#2459b8' }, dark: { acc: '#3167c8', 'acc-tx': '#629bff' } }, shape: { radius: 0.5 }, rules: 'hairline' };
      b.list.set('harbour', [{ theme: t, version: 1, savedAt: Date.now() - 3_600_000, savedBy: 'agent', note: 'Made by Claude Code in “Tidy the docs”' }]);
    }
  }
  return b;
}

const newest = (b: Book, id: string) => builtin(id) ?? b.list.get(id)?.at(-1);

function put(m: Inside, b: Book, theme: Theme, by: ThemeKept['savedBy'], note?: string): ThemeKept {
  const v = b.list.get(theme.id) ?? [];
  const k: ThemeKept = { theme, version: (v.at(-1)?.version ?? 0) + 1, savedAt: Date.now(), savedBy: by, ...(note ? { note } : {}) };
  v.push(k);
  while (v.length > 50) v.shift();
  b.list.set(theme.id, v);
  m.emit('theme', { theme: k });
  return k;
}

function setDefault(m: Inside, id: string) {
  const s = settingsOf(m.w);
  const next = id === THEME_DEFAULT ? undefined : id;
  if (s.defaultTheme === next) return;
  if (next) s.defaultTheme = next;
  else delete s.defaultTheme;
  m.emit('settings', { settings: { ...s } });
}

const SHIPPED = ['Figtree', 'JetBrains Mono', 'Silkscreen'];
/** The families the stand-in's Google Fonts has. */
const WEB_FONTS = ['Nunito', 'IBM Plex Sans', 'Lora'];

/** Round 17: the stand-in's Iconify. "tabler" has a glyph for every Lumen name (a small square, a ring and a bar,
 *  so it is plainly not the app's own); "lucide" has them too, except that the first three of Lumen's names are
 *  known only by "lu-" names (a map must give them). Nothing comes from the internet. */
async function standinSet(s: { set: string; map?: Record<string, string> }): Promise<{ set: string; credit: string; icons: Record<string, { body: string; width: number; height: number }> } | string> {
  const { APP_ICON_NAMES } = await import('../../theme/format');
  if (s.set !== 'tabler' && s.set !== 'lucide') return `"${s.set}" is not an approved icon set.`;
  const has = (x: string) => s.set === 'tabler' || !APP_ICON_NAMES.slice(0, 3).includes(x) || false;
  const icons: Record<string, { body: string; width: number; height: number }> = {};
  const missing: string[] = [];
  for (const n of APP_ICON_NAMES) {
    const x = s.map?.[n] ?? n;
    const ok = x.startsWith('lu-') ? s.set === 'lucide' && APP_ICON_NAMES.slice(0, 3).includes(x.slice(3)) : has(x);
    if (!ok) missing.push(x === n ? n : `${n} (as ${x})`);
    else icons[n] = { body: '<g fill="none" stroke="currentColor" stroke-width="2"><rect x="4" y="4" width="16" height="16"/><circle cx="12" cy="12" r="3"/></g>', width: 24, height: 24 };
  }
  if (missing.length) return `${s.set} covers ${APP_ICON_NAMES.length - missing.length} of Lumen's ${APP_ICON_NAMES.length} icons; a theme's icon set must cover every one. Missing (${missing.length}): ${missing.join(', ')}. Give iconSet.map entries from these Lumen names to names ${s.set} has.`;
  return { set: s.set, credit: 'Stand-in set, MIT License', icons };
}

export async function handle(m: Inside, method: P.Method, p: Record<string, unknown>): Promise<unknown> {
  const b = bookOf(m.w);
  const { checkTheme } = method === 'theme.save' ? await import('../../theme/format') : { checkTheme: () => [] as string[] };
  switch (method) {
    case 'theme.list': {
      const kept = [...b.list.values()].map((v) => v.at(-1)!).sort((a, c) => a.theme.name.localeCompare(c.theme.name));
      const d = settingsOf(m.w).defaultTheme;
      return { themes: [...BUILTIN, ...kept], defaultTheme: d && newest(b, d) ? d : THEME_DEFAULT };
    }
    case 'theme.get': {
      const id = String(p.id);
      if (builtin(id)) return { theme: builtin(id), history: [{ version: 1, savedAt: 0, savedBy: 'lumen' }] };
      const v = b.list.get(id);
      if (!v) throw new EngineError('not-found', `no theme ${id}`);
      const k = p.version === undefined ? v.at(-1)! : v.find((x) => x.version === p.version);
      if (!k) throw new EngineError('not-found', `${id} has no version ${p.version} kept`);
      return { theme: k, history: [...v].reverse().map(({ version, savedAt, savedBy, note }) => ({ version, savedAt, savedBy, ...(note ? { note } : {}) })) };
    }
    case 'theme.save': {
      const t = p.theme as Theme;
      if (builtin(t?.id)) throw bad(`"${t.id}" is a built-in theme and can't be changed; save it under another id (theme create from it).`);
      const problems = checkTheme(t);
      // As the engine words it (themes.rs refused): every problem at once, numbered.
      if (problems.length) throw bad(`This theme was not saved: ${problems.length} to fix, all of them listed here.${problems.some((x) => x.includes(':1; text needs')) ? ' Lumen keeps text readable: a theme may look however the person likes, odd or ugly included, but every text must read 4.5:1 on its ground.' : ''} ${problems.map((x, i) => `${i + 1}. ${x}`).join(' ')} (theme check takes the same fields and answers this way without saving.)`);
      // Round 17: a Google Fonts family the theme names is fetched by the engine before it saves (here, a stand-in
      // that knows a few families; any other is one Google Fonts has not).
      // Round 17: an icon set must cover every icon Lumen draws (the stand-in's Iconify, below).
      if (t.icons === 'set' && t.iconSet) {
        const r = await standinSet(t.iconSet);
        if (typeof r === 'string') throw bad(`This theme was not saved: iconSet: ${r}`);
      }
      for (const f of [t.fonts?.body, t.fonts?.mono, t.fonts?.title]) {
        if (f && !SHIPPED.includes(f) && !WEB_FONTS.includes(f)) throw bad(`This theme was not saved: fonts: "${f}" is not a font Lumen ships, and it could not be taken from Google Fonts: Google Fonts has no family "${f}".`);
      }
      const last = b.list.get(t.id)?.at(-1);
      if (last && JSON.stringify(last.theme) === JSON.stringify(t)) return { theme: last };
      return { theme: put(m, b, { ...t, by: t.by === 'lumen' ? 'person' : t.by }, 'person', p.note as string | undefined) };
    }
    case 'theme.delete': {
      const id = String(p.id);
      if (builtin(id)) throw bad(`"${id}" is built in and can't be deleted.`);
      if (!b.list.delete(id)) throw new EngineError('not-found', `no theme ${id}`);
      m.emit('theme.gone', { id });
      if (settingsOf(m.w).defaultTheme === id) setDefault(m, THEME_DEFAULT);
      return {};
    }
    case 'theme.restore': {
      const v = b.list.get(String(p.id));
      const old = v?.find((x) => x.version === p.version);
      if (!old) throw new EngineError('not-found', 'no such version');
      return { theme: put(m, b, structuredClone(old.theme), 'person', `Restored version ${p.version}`) };
    }
    case 'theme.use': {
      const id = String(p.id);
      if (!newest(b, id)) throw new EngineError('not-found', `no theme ${id}`);
      setDefault(m, id);
      return { defaultTheme: id };
    }
    case 'theme.icons': {
      const r = await standinSet(p.iconSet as { set: string; map?: Record<string, string> });
      if (typeof r === 'string') throw bad(r);
      return r;
    }
    case 'theme.font': {
      // Round 17: the faces of a kept family. The stand-in's "Google" answers with the app's own Figtree bytes under
      // the family's name (nothing comes from the internet).
      const family = String(p.family);
      if (!WEB_FONTS.includes(family)) throw bad(`Google Fonts has no family "${family}".`);
      const url = (await import('../../fonts/figtree-latin.woff2?url')).default;
      const bytes = new Uint8Array(await (await fetch(url)).arrayBuffer());
      let bin = '';
      for (const x of bytes) bin += String.fromCharCode(x);
      const data = btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
      (globalThis as { __lumenFontsAsked?: string[] }).__lumenFontsAsked = [...((globalThis as { __lumenFontsAsked?: string[] }).__lumenFontsAsked ?? []), family];
      // r18-agyuse: which asks were only a row's preview.
      if (p.preview) (globalThis as { __lumenFontPreviews?: string[] }).__lumenFontPreviews = [...((globalThis as { __lumenFontPreviews?: string[] }).__lumenFontPreviews ?? []), family];
      return { family, faces: [{ weight: '300 900', style: 'normal', unicodeRange: 'U+0000-00FF', data }] };
    }
    case 'theme.report':
      b.reports.push({ id: String(p.id), version: Number(p.version), problems: (p.problems as string[]) ?? [] });
      // For the checkers: what the devices reported.
      (globalThis as { __lumenThemeReports?: unknown }).__lumenThemeReports = b.reports;
      return {};
  }
  throw bad(method);
}

/** For the checker: what the devices reported. */
export function reportsOf(w: World) {
  return bookOf(w).reports;
}
