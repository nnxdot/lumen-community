// THEMES.md: which theme this device shows, and showing it. The themes are the engine's (`theme.list`, kept current by
// the `theme`, `theme.gone` and `settings` events), with the app's own built-in files under them so Next and Phosphor
// are there even before the engine answers or with an engine that has no themes. A device follows the computer's
// default theme (`settings.defaultTheme`) unless the person chose one on it (kept in this browser's storage). Each
// change is put on the page at once, checked live (live-check.ts) and reported to the engine; a refusal puts the look
// before back. Safe start (Shift held as the computer's app opens, `?safe=1`, or the wanted look refused twice in a
// row) shows Next for this session and keeps the choice. Loaded after the first frame: accent.js has put the last
// look on already, so nothing flashes.
import { mount, unmount } from 'svelte';
import type { App } from '../state/app.svelte';
import type { Shell } from '../shell/types';
import type * as P from '../protocol/types';
import type { Theme, ThemeKept } from '../protocol/types-themes';
import { watchWorkingColour } from './working-colour';
import { compile } from './compile';
import { keysNow, liveProblems, type Keys } from './live-check';
import { holdsKept, keptLook, lookNow, putLook, NEXT, normal, THEME_DEFAULT, type Compiled } from './look';
import { groundShell, groundsOf, keepGrounds } from './ground';
import { WT } from './words';
import { webFonts } from './webfonts';
import { loadIconSet } from './iconset.svelte';
import { marks, useMarks } from '../marks/draw.svelte';
import { installLookKeys } from './commands';
import { pressedAt, themeChange } from '../theme-motion';

const CHOICE = 'lumen.look.choice';
/** Round 23 (lane nightstart): the computer's default theme as last heard, so a phone that follows it wants the same
 *  theme at the next start before the engine has answered (or when it can't be reached). */
const DEFAULT = 'lumen.look.default';
const FAILS = 'lumen.look.fails';
/** How long a first finding waits to be looked at again (ms): past the app's transitions (at most 300 ms). */
const SETTLE = 450;

const files = import.meta.glob('./builtin/*.json', { eager: true, import: 'default' }) as Record<string, Theme>;
/** The app's own built-in themes: Next first, then by name. */
export const BUILTIN: ThemeKept[] = Object.values(files)
  .map((t) => ({ theme: normal(t), version: 1, savedAt: 0, savedBy: 'lumen' as const, builtin: true }))
  .sort((a, b) => (a.theme.id === THEME_DEFAULT ? -1 : b.theme.id === THEME_DEFAULT ? 1 : a.theme.name.localeCompare(b.theme.name)));

const store = (k: string, v: string | null) => {
  try {
    if (v === null) localStorage.removeItem(k);
    else localStorage.setItem(k, v);
  } catch {
    /* a private window: kept for this session only */
  }
};
const read = (k: string) => {
  try {
    return localStorage.getItem(k);
  } catch {
    return null;
  }
};

export type SafeWhy = 'shift' | 'failed' | 'asked';

class Looks {
  themes = $state.raw<ThemeKept[]>(BUILTIN);
  defaultId = $state(read(DEFAULT) || THEME_DEFAULT);
  /** This device's own choice; null: it follows the computer's default. */
  choice = $state<string | null>(read(CHOICE));
  /** Why this session shows Next whatever is chosen. */
  safe = $state<SafeWhy | null>(null);
  /** The last refusal, in words. */
  refused = $state<string | null>(null);
  /** Round 26 (item 51): the theme that last refusal was about, so its card says it wasn't used. */
  refusedId = $state<string | null>(null);
  /** The theme and version on the page now. */
  shownId = $state(THEME_DEFAULT);
  shownVersion = $state(1);
  engineHas = $state(false);
  /** Round 27 (item 80): the next look put on was asked for by the person (a look card, the reset key): it comes in
   *  with motion. Anything else (the start, a sync from the computer) goes on as before, at once. */
  private moving = false;
  /** Round 18: the theme whose fonts or icons are being fetched before it goes on (its row says so). */
  preparing = $state<string | null>(null);
  app: App | null = null;
  private busy: Promise<void> = Promise.resolve();
  /** The look is on the page (its attributes at least) since this start. */
  private started = false;
  /** The version refused on this page: not tried again until it changes or the person asks for it. */
  private refusedKey: string | null = null;
  /** Round 23 (lane nightstart): the engine's list has been read (or the engine has none) since this start. Until
   *  then a wanted theme that isn't among the built-in ones is not known here, and the look accent.js put on from the
   *  last start stays on rather than Next's default light (the white flash at 3am). */
  listed = false;

  /** The theme this device wants now. */
  get wantedId() {
    return this.choice ?? this.defaultId;
  }
  find(id: string): ThemeKept | undefined {
    return this.themes.find((k) => k.theme.id === id);
  }
  get shown(): ThemeKept {
    return this.find(this.shownId) ?? BUILTIN[0];
  }
  /** On a phone or tablet the choice is the device's; on the computer itself it is the computer's default. */
  get local() {
    return !!this.app && !this.app.client;
  }

  setList(r: { themes: ThemeKept[]; defaultTheme: string }) {
    const byId = new Map(BUILTIN.map((k) => [k.theme.id, k]));
    for (const k of r.themes) byId.set(k.theme.id, { ...k, theme: normal(k.theme) });
    this.themes = [...byId.values()].sort((a, b) => (a.builtin === b.builtin ? (a.builtin ? 0 : a.theme.name.localeCompare(b.theme.name)) : a.builtin ? -1 : 1));
    this.setDefault(r.defaultTheme);
  }

  private setDefault(id: string | undefined) {
    this.defaultId = id || THEME_DEFAULT;
    store(DEFAULT, this.defaultId === THEME_DEFAULT ? null : this.defaultId);
  }

  onEvent(f: P.EventFrame) {
    if (f.event === 'theme') {
      const k = { ...f.data.theme, theme: normal(f.data.theme.theme) };
      const rest = this.themes.filter((x) => x.theme.id !== k.theme.id);
      this.setList({ themes: [...rest.filter((x) => !x.builtin), k], defaultTheme: this.defaultId });
      this.decide();
    } else if (f.event === 'theme.gone') {
      this.themes = this.themes.filter((x) => x.builtin || x.theme.id !== f.data.id);
      if (this.choice === f.data.id) this.choose(null);
      this.decide();
    } else if (f.event === 'settings') {
      this.setDefault(f.data.settings.defaultTheme);
      this.decide();
    }
  }

  async refresh(tries = 0) {
    const app = this.app;
    // The connection can say open a moment before hello's answer (the engine's features) is read: wait for it, a while.
    if (app && !(app as unknown as { info?: unknown }).info && tries < 40) return void setTimeout(() => void this.refresh(tries + 1), 50);
    if (!app || !app.has('themes')) {
      this.engineHas = false;
      // Nothing to wait for: the engine has no themes, so the built-in ones are all there is (tries ran out with no
      // answer: the same, the engine is too old or not there).
      if (app) this.listed = true;
      return this.decide();
    }
    this.engineHas = true;
    try {
      this.setList(await app.engine.call('theme.list', {}));
    } catch {
      /* a guest, or an engine that refused: the built-in themes */
    }
    this.listed = true;
    this.decide();
  }

  choose(id: string | null) {
    this.choice = id;
    store(CHOICE, id);
  }

  /** Puts the wanted theme on the page when it is not what is shown (one change at a time). */
  decide(force = false) {
    this.busy = this.busy.then(() => this.show(force));
    return this.busy;
  }

  /** Round 26 (lane look, item 51; Sam: "sometimes phosphor-esque themes wont let me pick them"): one change, which
   *  never leaves the queue broken. Before, anything thrown while a look was put on (a theme's fields an older or
   *  newer Lumen wrote, a measure, a font) rejected `busy`, and every later `busy.then` was skipped: each pick after it
   *  did nothing at all until the app was opened again. Now the look before is put back and the person is told why. */
  private async show(force: boolean) {
    const prev = lookNow();
    const prevId = this.shownId;
    const prevVersion = this.shownVersion;
    try {
      await this.showing(force);
    } catch (e) {
      this.preparing = null;
      try {
        putLook(prev, true);
      } catch {
        /* the page as it is */
      }
      this.shownId = prevId;
      this.shownVersion = prevVersion;
      const k = this.find(this.wantedId) ?? BUILTIN[0];
      const why = e instanceof Error ? e.message : String(e);
      console.warn(`Lumen couldn't put ${k.theme.name} on: ${why}`);
      this.refused = WT.couldNotShow(k.theme.name, why);
      this.refusedId = k.theme.id;
      this.app?.warn(WT.refusedShort(k.theme.name));
    }
  }

  private async showing(force: boolean) {
    const fails = this.fails();
    // Round 23 (lane nightstart): a theme not known here yet (a custom one, synced from the computer) while the
    // engine's list hasn't come: the look kept from the last start stays on as it is, its grounds with it.
    if (holdsKept({ wantedId: this.wantedId, known: !!this.find(this.wantedId), listed: this.listed, safe: !!this.safe, force, keptId: keptLook()?.id ?? null, showingId: lookNow().id })) return;
    let k = this.find(this.wantedId) ?? BUILTIN[0];
    if (!this.safe && fails.key === `${k.theme.id}@${k.version}` && fails.n >= 2) {
      this.safe = 'failed';
      this.offerReset();
    }
    if (this.safe) k = BUILTIN[0];
    const key = `${k.theme.id}@${k.version}`;
    if (key === this.refusedKey && !force) return;
    const next = compile(k);
    const prev = lookNow();
    const same = prev.id === next.id && prev.css === next.css && JSON.stringify(prev.attrs) === JSON.stringify(next.attrs);
    if (same && !force && this.started) {
      useMarks(k.theme);
      this.shownId = k.theme.id;
      this.shownVersion = k.version;
      return;
    }
    const wasStarted = this.started;
    this.started = true;
    // Next with nothing of its own is today's own look: nothing to check, so nothing measured.
    const checked = !(k.theme.id === THEME_DEFAULT && !next.css);
    // Round 17: a Google Fonts family it names, from the engine, before it is put on (so the check sees it). Round 18:
    // its row says it is getting ready meanwhile (a theme that came by sync before its fonts or icons), and a choice
    // made while it waits wins: this one is left to the next turn of the queue rather than put on late.
    this.preparing = k.theme.id;
    try {
      await Promise.all([webFonts(this.app, k.theme), loadIconSet(this.app, k.theme)]);
    } finally {
      this.preparing = null;
    }
    const nowWanted = this.safe ? BUILTIN[0].theme.id : (this.find(this.wantedId) ?? BUILTIN[0]).theme.id;
    if (nowWanted !== k.theme.id) return;
    this.shownId = k.theme.id;
    this.shownVersion = k.version;
    // Round 18: a theme is judged alone, against the app's own look (Next), never against the theme shown before it:
    // compared with the look before, one theme's verdict hung on which other theme was on (Brutal passed after Next and
    // was refused after a roomy theme). Next goes on, its keys are measured and the theme goes on in this one task, so
    // nothing is painted in between.
    // Round 23 (lane themes): a theme kept from before today's checks (saved on this computer, or come by sync from one
    // with an older Lumen) is checked again here, as THEMES.md says each device does as it shows it. One the checks now
    // refuse (a pair added since, such as on-fill on fill-green) is never put on: the look before stays, and the person
    // sees why with the reset key, as after a refusal by the live check.
    const stale = checked && !k.builtin ? (await import('./format')).checkTheme(k.theme) : [];
    if (stale.length && (this.safe ? BUILTIN[0].theme.id : (this.find(this.wantedId) ?? BUILTIN[0]).theme.id) !== k.theme.id) return;
    let before: Keys = new Map();
    // Round 18 (lane marks): its agent marks with it, the ones before kept to put back if it is refused.
    const prevMarks = marks.theme;
    const put = () => {
      if (checked && !stale.length) {
        putLook(NEXT, false);
        before = keysNow();
      }
      if (!stale.length) {
        useMarks(k.theme);
        putLook(next, false);
      }
    };
    // Round 27 (item 80, Sam's D): a look the person picked comes in as one movement over the page as it was (Next's
    // measure and the new look go on while the old page is held as a picture). To or from a look of pixel icons
    // (Phosphor) in square cells from the pressed card; any other in the ripple.
    const moving = this.moving && wasStarted && !stale.length && prev.id !== next.id;
    this.moving = false;
    if (moving) {
      const pixel = (id: string) => this.find(id)?.theme.icons === 'pixel';
      await themeChange(pixel(prev.id) || pixel(k.theme.id) ? 'pixels' : 'ripple', put, { from: pressedAt() });
    } else put();
    if (checked && !stale.length) {
      await new Promise<void>((r) => requestAnimationFrame(() => requestAnimationFrame(() => r())));
      await document.fonts?.ready;
    }
    let problems = stale.length ? stale : checked ? liveProblems(before) : [];
    // Round 17: a key caught mid-change (a transition, a toast coming in, a font still swapping) is not the theme's
    // fault. What the check finds is looked at again once things have settled, and only what is still wrong refuses.
    if (problems.length && !stale.length) {
      await new Promise<void>((r) => setTimeout(r, SETTLE));
      await new Promise<void>((r) => requestAnimationFrame(() => r()));
      const again = liveProblems(before);
      const who = (x: string) => x.slice(0, x.indexOf('”') + 1);
      const first = new Set(problems.map(who));
      problems = again.filter((x) => first.has(who(x)));
    }
    // Round 18: a built-in theme (Next, Phosphor) is Lumen's own, checked by its own checkers on every screen it has; the
    // live check never refuses it. What it found here is said in the console for whoever builds Lumen, not as a
    // refusal: Phosphor was refused on a phone, where its wider type clipped a key or two by a third, and the person
    // was left without it.
    if (problems.length && k.builtin) {
      console.warn(`Lumen's live check, ${k.theme.name} (kept on, a built-in theme): ${problems.join(' ')}`);
      problems = [];
    }
    if (problems.length) {
      putLook(prev, true);
      marks.theme = prevMarks;
      this.shownId = prev.id;
      this.shownVersion = prev.version;
      this.refusedKey = key;
      store(FAILS, JSON.stringify({ key, n: fails.key === key ? fails.n + 1 : 1 }));
      this.refused = WT.refused(k.theme.name, problems);
      this.refusedId = k.theme.id;
      this.app?.warn(WT.refusedShort(k.theme.name));
      this.offerReset();
    } else {
      putLook(next, true);
      keepGrounds(groundsOf(k.theme, BUILTIN[0].theme));
      this.refusedKey = null;
      // The wanted theme passed: its count of refusals starts again (Next shown in its stead clears nothing).
      if (fails.key && k.theme.id === this.wantedId && !this.safe && fails.key !== key) store(FAILS, null);
      this.refused = null;
      this.refusedId = null;
    }
    this.report(k, problems);
  }

  private fails(): { key: string; n: number } {
    try {
      const v = JSON.parse(read(FAILS) || 'null');
      return v && typeof v.key === 'string' ? v : { key: '', n: 0 };
    } catch {
      return { key: '', n: 0 };
    }
  }

  private report(k: ThemeKept, problems: string[]) {
    const app = this.app;
    if (!app || !this.engineHas || app.status !== 'open') return;
    void app.engine.call('theme.report', { id: k.theme.id, version: k.version, problems }).catch(() => {});
  }

  // ---------- what the person does ----------

  /** Use: on the computer, its default (every device following it repaints); on a phone, this phone's own. */
  async use(id: string) {
    const app = this.app;
    if (this.safe) this.safe = null;
    this.refusedKey = null;
    // Round 26 (item 51): a pick is the person asking for this theme. Its refusals so far are forgotten, so it is put
    // on and judged again (a theme refused twice was held as "failed twice in a row" for good: Next stayed on, the
    // tick stayed on Next, and every pick of it did nothing she could see). If it is refused again, she reads why.
    // Round 26 (item 52): picking Next does all the reset key did (it is gone from Appearance): every count of
    // refusals forgotten, safe start ended, Next put on again even where it looks the same.
    const f = this.fails();
    if (id === THEME_DEFAULT || f.key.startsWith(`${id}@`)) store(FAILS, null);
    this.refused = null;
    this.refusedId = null;
    this.moving = true;
    if (this.local && this.engineHas && app) {
      this.choose(null);
      try {
        this.defaultId = (await app.engine.call('theme.use', { id })).defaultTheme;
      } catch (e) {
        app.fail(e);
      }
    } else this.choose(id);
    return this.decide(id === THEME_DEFAULT);
  }

  /** A phone goes back to following its computer. */
  follow() {
    this.choose(null);
    return this.decide();
  }

  /** The reset key (floating, after a refusal or in a safe start) and the command: back to Next on this device (on
   *  the computer, as its default too). Picking Next in Appearance does the same (`use`). */
  async reset() {
    store(FAILS, null);
    this.refused = null;
    this.refusedId = null;
    await this.use(THEME_DEFAULT);
    this.safe = null;
    return this.decide(true);
  }

  /** Saves a theme (the engine checks it again); the words of a refusal are thrown. */
  async save(t: Theme, note?: string): Promise<ThemeKept> {
    const { checkTheme } = await import('./format');
    const problems = checkTheme(t);
    if (problems.length) throw new Error(problems.join(' '));
    const app = this.app;
    if (!app || !this.engineHas) throw new Error(WT.noEngine);
    const r = await app.engine.call('theme.save', { theme: t, ...(note ? { note } : {}) });
    const k = { ...r.theme, theme: normal(r.theme.theme) };
    this.setList({ themes: [...this.themes.filter((x) => !x.builtin && x.theme.id !== k.theme.id), k], defaultTheme: this.defaultId });
    return k;
  }

  /** A free id like `base`, `base-2`… */
  freeId(base: string) {
    const b = base.replace(/[^a-z0-9-]/g, '-').replace(/-+/g, '-').replace(/^-|-$/g, '').slice(0, 34) || 'theme';
    let id = b;
    for (let n = 2; this.find(id); n++) id = `${b}-${n}`;
    return id;
  }

  async duplicate(id: string) {
    const k = this.find(id);
    if (!k) return;
    const name = WT.copyOf(k.theme.name);
    return this.save({ ...structuredClone($state.snapshot(k.theme) as Theme), id: this.freeId(`${k.theme.id}-copy`), name, by: 'person' }, WT.copiedFrom(k.theme.name));
  }
  async rename(id: string, name: string) {
    const k = this.find(id);
    if (!k || k.builtin || !name.trim()) return;
    return this.save({ ...(structuredClone($state.snapshot(k.theme)) as Theme), name: name.trim() }, WT.renamed);
  }
  async remove(id: string) {
    const app = this.app;
    if (!app) return;
    await app.engine.call('theme.delete', { id });
    this.themes = this.themes.filter((x) => x.builtin || x.theme.id !== id);
    if (this.choice === id) this.choose(null);
    return this.decide();
  }
  async restore(id: string, version: number) {
    const app = this.app;
    if (!app) return;
    await app.engine.call('theme.restore', { id, version });
  }
  history(id: string) {
    return this.app!.engine.call('theme.get', { id });
  }

  /** A tweak: the theme shown made the person's own (“My <theme>”, made the first time) with one field changed. */
  async tweak(change: (t: Theme) => void) {
    const k = this.shown;
    const mine = k.theme.by === 'person' && !k.builtin;
    const t = structuredClone($state.snapshot(k.theme)) as Theme;
    if (!mine) {
      t.id = this.find(`my-${k.theme.id}`) ? `my-${k.theme.id}` : this.freeId(`my-${k.theme.id}`);
      t.name = WT.mine(k.theme.name).slice(0, 60);
      t.by = 'person';
    }
    change(t);
    const saved = await this.save(t, WT.tweaked);
    if (saved.theme.id !== this.wantedId) await this.use(saved.theme.id);
    else await this.decide();
    return saved;
  }

  /** The theme file, to save. */
  exportText(id: string) {
    const k = this.find(id);
    return k ? JSON.stringify(k.theme, null, 2) + '\n' : '';
  }

  /** A theme file read in: checked, given a free id when it would replace a built-in one or another's, saved. */
  async importText(text: string): Promise<ThemeKept> {
    let t: Theme;
    try {
      t = normal(JSON.parse(text) as Theme);
    } catch {
      throw new Error(WT.notJson);
    }
    if (!t || typeof t !== 'object' || typeof t.id !== 'string') throw new Error(WT.notTheme);
    // A file may leave out what it does not change: Next's values fill it.
    const { BASE } = await import('./format');
    t = { ...structuredClone(BASE), ...t, modes: { light: { ...(t.modes?.light ?? {}) }, dark: { ...(t.modes?.dark ?? {}) } }, fonts: { ...BASE.fonts, ...(t.fonts ?? {}) }, shape: { ...BASE.shape, ...(t.shape ?? {}) } };
    if (this.find(t.id)?.builtin || t.by === 'lumen') t = { ...t, id: this.freeId(t.id), by: 'person' };
    return this.save(t, WT.imported);
  }

  private resetHost: { el: HTMLElement; c: Record<string, unknown> } | null = null;
  /** The plain reset key, floating, after a refusal or in a safe start (ResetKey.svelte, its own fixed styles). */
  offerReset() {
    if (this.resetHost || typeof document === 'undefined') return;
    void import('./ResetKey.svelte').then((m) => {
      if (this.resetHost) return;
      const el = document.createElement('div');
      document.body.appendChild(el);
      this.resetHost = { el, c: mount(m.default, { target: el, props: { looks: this, onclose: () => this.closeReset() } }) as Record<string, unknown> };
    });
  }
  closeReset() {
    if (!this.resetHost) return;
    void unmount(this.resetHost.c);
    this.resetHost.el.remove();
    this.resetHost = null;
  }
}

export const looks = new Looks();

/** At start (Host.svelte, OneWindow.svelte): follow the engine's themes and this device's choice. Returns the stop. */
export function startLooks(app: App, shell: Shell | undefined): () => void {
  looks.app = app;
  groundShell(shell);
  const q = new URLSearchParams(location.search);
  if (q.get('safe') === '1') looks.safe = 'asked';
  const offEvents = app.engine.listen((f) => {
    if (f.event === 'theme' || f.event === 'theme.gone' || f.event === 'settings') looks.onEvent(f);
  });
  let wasOpen = false;
  const offStatus = app.engine.onStatus((s) => {
    const open = s === 'open';
    if (open && !wasOpen) void looks.refresh();
    wasOpen = open;
  });
  // The look this device wants from what is known now (the built-in themes), at once; the engine's list follows.
  void looks.decide();
  if (app.status === 'open') {
    wasOpen = true;
    void looks.refresh();
  }
  // Another window of this app chose: follow it.
  const onStorage = (e: StorageEvent) => {
    if (e.key === CHOICE) {
      looks.choice = e.newValue;
      void looks.decide();
    }
  };
  window.addEventListener('storage', onStorage);
  void shell?.prefs().then((p) => {
    if (p?.safeStart && !looks.safe) {
      looks.safe = 'shift';
      void looks.decide();
    }
    if (looks.safe) looks.offerReset();
  }, () => {});
  if (looks.safe) looks.offerReset();
  const offKeys = installLookKeys(app);
  const offColour = watchWorkingColour();
  (window as unknown as { __lumenLooks?: Looks }).__lumenLooks = looks;
  return () => {
    offEvents();
    offStatus();
    offKeys();
    offColour();
    window.removeEventListener('storage', onStorage);
    looks.closeReset();
    if (looks.app === app) looks.app = null;
  };
}

export type { Compiled };
export { NEXT };
