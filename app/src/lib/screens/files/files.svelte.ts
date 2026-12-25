// The Files panel's state for one thread (PROTOCOL-2.md, "The Files panel"): its folder read a folder at a time as
// folders open (a folder of 50,000 files comes 1,000 at a time, and only the rows on screen are drawn), the filter's
// matches from the engine's own search, the files this thread changed (from its review), the agents' instruction
// files at the top, and what was typed into a file and not saved (per thread, kept across a restart: kept.ts).
import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import type * as P from '../../protocol/types';
import type { App } from '../../state/app.svelte';
import { dropDraft, keepDraft, keptDrafts } from './kept';

export const INSTRUCTIONS = ['CLAUDE.md', 'AGENTS.md'];
const PICTURE = /\.(png|jpe?g|gif|webp|svg)$/i;
export const isPicture = (p: string) => PICTURE.test(p);
export const isMarkdown = (p: string) => /\.md$/i.test(p);
export const baseName = (p: string) => p.slice(p.lastIndexOf('/') + 1);
export const dirOf = (p: string) => (p.includes('/') ? p.slice(0, p.lastIndexOf('/')) : '');

export interface Folder {
  entries: P.FileEntry[];
  total: number;
  loading: boolean;
  error?: string;
}
export type Row =
  | { k: 'head'; key: string; text: string; count?: number }
  | { k: 'dir'; key: string; path: string; name: string; depth: number; open: boolean; changed: boolean; link?: boolean }
  | { k: 'file'; key: string; path: string; name: string; depth: number; size?: number; status?: P.FileStatus; link?: boolean }
  | { k: 'out'; key: string; path: string; name: string; depth: number }
  | { k: 'more'; key: string; dir: string; depth: number; left: number }
  | { k: 'note'; key: string; text: string; depth: number; retry?: string }
  | { k: 'changed'; key: string; path: string; status: P.FileStatus; add: number; del: number }
  | { k: 'instr'; key: string; name: string; there: boolean }
  | { k: 'hit'; key: string; path: string; status?: P.FileStatus };

/** What was typed into a file and not saved: the file as read when the typing began (null: it was not there). */
export interface Draft {
  base: P.FileRead | null;
  text: string;
}
/** Every thread's drafts, by `threadId\npath`: Back, another file or another thread never loses one. Round 24 (item
 *  5): nor a restart or a killed app: each change is kept in this device's storage too (kept.ts), and read back here. */
class KeptDrafts extends SvelteMap<string, Draft> {
  set(key: string, d: Draft) {
    super.set(key, d);
    keepDraft(key, d);
    return this;
  }
  delete(key: string) {
    dropDraft(key);
    return super.delete(key);
  }
}
export const drafts = new KeptDrafts();
for (const [k, d] of keptDrafts()) SvelteMap.prototype.set.call(drafts, k, d);
export const draftKey = (id: string, path: string) => `${id}\n${path}`;
export function draftsOf(id: string) {
  const out: string[] = [];
  for (const [k, d] of drafts) if (k.startsWith(id + '\n') && d.text !== (d.base?.text ?? null)) out.push(k.slice(id.length + 1));
  return out;
}

/** Recently opened files, per project (or thread), on this device: Go to File puts them first. */
const RECENT = 'lumen-next.files.recent';
export function recent(scope: string): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(RECENT) || '{}');
    return Array.isArray(v[scope]) ? v[scope].filter((x: unknown) => typeof x === 'string').slice(0, 10) : [];
  } catch {
    return [];
  }
}
export function remember(scope: string, path: string) {
  try {
    const v = JSON.parse(localStorage.getItem(RECENT) || '{}');
    v[scope] = [path, ...(Array.isArray(v[scope]) ? v[scope] : []).filter((x: string) => x !== path)].slice(0, 10);
    const ks = Object.keys(v);
    for (let i = 0; i < ks.length - 100; i++) delete v[ks[i]];
    localStorage.setItem(RECENT, JSON.stringify(v));
  } catch {
    /* no storage: nothing remembered */
  }
}

export class FilesCtl {
  folders = new SvelteMap<string, Folder>();
  expanded = new SvelteSet<string>();
  root = $state('');
  editors = $state.raw<P.FileEditor[]>([]);
  /** Why the thread's folder could not be read at all. */
  problem = $state<string | null>(null);
  review = $state.raw<P.Review | null>(null);
  filter = $state('');
  /** The changed files past the first 20 are shown (UI-RULES 13: 20, then Show all). */
  allChanged = $state(false);
  hits = $state.raw<string[]>([]);
  hitsCut = $state(false);
  searching = $state(false);
  private seq = 0;
  private off: (() => void) | null = null;
  private watching = false;
  private gone = false;

  constructor(
    readonly app: App,
    readonly id: string,
  ) {}

  /** Changed files by path, from the thread's review. */
  readonly changed = $derived.by(() => {
    const m = new Map<string, P.ReviewFile>();
    for (const f of this.review?.files ?? []) m.set(f.path, f);
    return m;
  });
  /** Folders that hold a changed file. */
  readonly changedDirs = $derived.by(() => {
    const s = new Set<string>();
    for (const p of this.changed.keys()) {
      let d = dirOf(p);
      while (d) {
        s.add(d);
        d = dirOf(d);
      }
    }
    return s;
  });

  start() {
    void this.load('');
    void this.reloadReview();
    this.watch(true);
  }
  destroy() {
    this.gone = true;
    this.watch(false);
    this.off?.();
  }

  /** The engine says when the thread's folder changes (the Preview pane's watch): what is open is read again. */
  private watch(on: boolean) {
    if (!this.app.has('preview-watch') || on === this.watching) return;
    this.watching = on;
    if (on)
      this.off ??= this.app.engine.listen((f) => {
        if (f.event === 'preview.changed' && f.data.threadId === this.id) this.refresh();
      });
    void this.app.engine.call('preview.watch', { threadId: this.id, on }).catch(() => {
      if (on) this.watching = false;
    });
  }

  async reloadReview() {
    try {
      this.review = await this.app.engine.reviewGet({ threadId: this.id });
    } catch {
      this.review = null;
    }
  }

  /** Every folder on screen read again, keeping how far each was shown. */
  refresh() {
    if (this.gone) return;
    for (const [dir, f] of this.folders) if (dir === '' || this.expanded.has(dir)) void this.load(dir, 0, Math.max(f.entries.length, 1));
    void this.reloadReview();
    if (this.filter.trim()) void this.search(this.filter);
  }

  async load(dir: string, from = 0, upTo = 0) {
    const had = this.folders.get(dir);
    this.folders.set(dir, { entries: had?.entries ?? [], total: had?.total ?? 0, loading: true });
    try {
      let entries = from ? [...(had?.entries ?? [])] : [];
      let total = 0;
      let at = from;
      do {
        const r = await this.app.engine.call('files.list', { threadId: this.id, dir, ...(at ? { from: at } : {}) });
        if (dir === '') {
          this.root = r.root;
          this.editors = r.editors ?? [];
          this.problem = null;
        }
        entries = at ? [...entries, ...r.entries] : r.entries;
        total = r.total;
        at = entries.length;
      } while (at < Math.min(upTo, total) && !this.gone);
      this.folders.set(dir, { entries, total, loading: false });
    } catch (e) {
      const m = e instanceof Error ? e.message : String(e);
      if (dir === '') this.problem = m;
      this.folders.set(dir, { entries: had?.entries ?? [], total: had?.total ?? 0, loading: false, error: m });
    }
  }

  toggle(dir: string) {
    if (this.expanded.has(dir)) this.expanded.delete(dir);
    else {
      this.expanded.add(dir);
      if (!this.folders.has(dir) || this.folders.get(dir)!.error) void this.load(dir);
    }
  }
  /** Opens the folders a path is in, so it shows in the tree. */
  reveal(path: string) {
    let d = dirOf(path);
    const chain: string[] = [];
    while (d) {
      chain.unshift(d);
      d = dirOf(d);
    }
    for (const c of chain) if (!this.expanded.has(c)) this.toggle(c);
  }

  async search(q: string) {
    const s = ++this.seq;
    const query = q.trim();
    if (!query) {
      this.hits = [];
      this.searching = false;
      return;
    }
    this.searching = true;
    try {
      const r = await this.app.engine.call('files.search', { threadId: this.id, query, limit: 50 });
      if (s !== this.seq) return;
      this.hits = r.paths;
      this.hitsCut = r.paths.length >= 50;
    } catch {
      if (s === this.seq) this.hits = [];
    } finally {
      if (s === this.seq) this.searching = false;
    }
  }

  /** The rows drawn, in order: the filter's matches; or the instruction files, what changed, and the tree. */
  readonly rows = $derived.by((): Row[] => {
    const out: Row[] = [];
    if (this.filter.trim()) {
      for (const p of this.hits) out.push({ k: 'hit', key: 'h:' + p, path: p, status: this.changed.get(p)?.status });
      return out;
    }
    const top = this.folders.get('');
    if (!top) return out;
    const names = new Set(top.entries.map((e) => e.name));
    out.push({ k: 'head', key: 'H:i', text: 'instructions' });
    for (const n of INSTRUCTIONS) out.push({ k: 'instr', key: 'i:' + n, name: n, there: names.has(n) });
    const ch = [...this.changed.values()];
    if (ch.length) {
      out.push({ k: 'head', key: 'H:c', text: 'changed', count: ch.length });
      for (const f of this.allChanged ? ch : ch.slice(0, 20)) out.push({ k: 'changed', key: 'c:' + f.path, path: f.path, status: f.status, add: f.add, del: f.del });
      if (!this.allChanged && ch.length > 20) out.push({ k: 'more', key: 'm:changed', dir: '\0changed', depth: 0, left: ch.length - 20 });
    }
    out.push({ k: 'head', key: 'H:a', text: 'all', count: top.total });
    this.walk('', 0, out);
    return out;
  });

  private walk(dir: string, depth: number, out: Row[]) {
    const f = this.folders.get(dir);
    if (!f) return;
    if (f.error && !f.entries.length) {
      out.push({ k: 'note', key: 'n:' + dir, text: f.error, depth, retry: dir });
      return;
    }
    if (!f.entries.length && !f.loading) {
      out.push({ k: 'note', key: 'n:' + dir, text: 'empty', depth });
      return;
    }
    for (const e of f.entries) {
      const path = dir ? `${dir}/${e.name}` : e.name;
      if (e.kind === 'folder') {
        const open = this.expanded.has(path);
        out.push({ k: 'dir', key: 'd:' + path, path, name: e.name, depth, open, changed: this.changedDirs.has(path), link: e.link });
        if (open) {
          if (this.folders.has(path)) this.walk(path, depth + 1, out);
          else out.push({ k: 'note', key: 'n:' + path, text: 'loading', depth: depth + 1 });
        }
      } else if (e.kind === 'file') out.push({ k: 'file', key: 'f:' + path, path, name: e.name, depth, size: e.size, status: this.changed.get(path)?.status, link: e.link });
      else out.push({ k: 'out', key: 'o:' + path, path, name: e.name, depth });
    }
    if (f.loading && f.entries.length < f.total) out.push({ k: 'note', key: 'l:' + dir, text: 'loading', depth });
    else if (f.loading && !f.entries.length) out.push({ k: 'note', key: 'l:' + dir, text: 'loading', depth });
    else if (f.entries.length < f.total) out.push({ k: 'more', key: 'm:' + dir, dir, depth, left: f.total - f.entries.length });
  }

  async open(how: 'app' | 'reveal' | 'editor', path: string, editor?: string) {
    await this.app.engine.call('files.open', { threadId: this.id, path, how, ...(editor ? { editor } : {}) });
  }
}
