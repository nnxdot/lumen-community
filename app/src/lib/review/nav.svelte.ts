// Round 9, lane review: finding one's way round a review and rejecting a change. Loaded with the review's pane, never
// in the first script. One ReviewNav per ReviewView: the file being read, the files grouped by folder, J K V C, the
// diff drawn Unified or Split, and revert and stage (PROTOCOL.md, "Review: revert and stage"), each asking first where
// it changes files.
import type * as P from '../protocol/types';
import type { App } from '../state/app.svelte';
import { PAGE, type FileState, type ReviewView } from '../state/review.svelte';
import { WRG } from '../words-review';

export type DiffMode = 'unified' | 'split';
const MODE_KEY = 'lumen.diffMode';
function readMode(): DiffMode {
  try {
    return localStorage.getItem(MODE_KEY) === 'split' ? 'split' : 'unified';
  } catch {
    return 'unified';
  }
}
/** Unified or Split (SHELL-30): this device's choice, kept in the browser's storage. */
export const diff = $state<{ mode: DiffMode }>({ mode: readMode() });
export function setMode(m: DiffMode) {
  diff.mode = m;
  try {
    localStorage.setItem(MODE_KEY, m);
  } catch {
    /* kept for this run only */
  }
}

export interface Group {
  dir: string;
  label: string;
  files: FileState[];
}
/** A folder's path short enough for a head: its first two folders and its last two. */
export function shortDir(dir: string) {
  const s = dir.split('/');
  return s.length > 4 ? `${s[0]}/${s[1]}/…/${s[s.length - 2]}/${s[s.length - 1]}` : dir;
}
export const dirOf = (p: string) => (p.lastIndexOf('/') > 0 ? p.slice(0, p.lastIndexOf('/')) : '');
export const nameOf = (p: string) => p.slice(p.lastIndexOf('/') + 1);

export type Asking = { path: string; hunk?: P.ReviewHunk };
export type Result = { ok: true } | { ok: false; text: string };

export class ReviewNav {
  cur = $state<string | null>(null);
  asking = $state<Asking | null>(null);
  /** The file or hunk being staged or reverted now, so a second press does not send it twice. */
  busy = $state<string | null>(null);
  committing = $state(false);
  /** Set by the pane that shows the diffs: brings a file's head to the top of the pane. */
  reveal: ((path: string) => void) | null = null;

  constructor(
    readonly app: App,
    readonly rv: ReviewView,
  ) {}

  get canRevert() {
    return this.app.has('review-revert');
  }
  get canStage() {
    return this.app.has('review-stage');
  }
  get working() {
    const s = this.app.shells.get(this.rv.threadId);
    return s?.run === 'working' || s?.run === 'waiting';
  }

  /** Each folder's place, the first time it was seen: a folder never moves while she reviews (a file reverted). */
  private seen = new Map<string, number>();
  /** The files by folder, each folder where its first file is in git's order. */
  groups = $derived.by((): Group[] => {
    const r = this.rv.review;
    if (!r) return [];
    const by = new Map<string, FileState[]>();
    for (const f of r.files) {
      const d = dirOf(f.path);
      if (!this.seen.has(d)) this.seen.set(d, this.seen.size);
    }
    for (const f of r.files) {
      const st = this.rv.files.get(f.path);
      if (!st) continue;
      const d = dirOf(f.path);
      const g = by.get(d);
      if (g) g.push(st);
      else by.set(d, [st]);
    }
    return [...by].sort((a, b) => this.seen.get(a[0])! - this.seen.get(b[0])!).map(([dir, files]) => ({ dir, label: dir ? shortDir(dir) : WRG.topFolder, files }));
  });
  /** Every file in the order the files column shows them; the pane draws them in the same order. */
  ordered = $derived(this.groups.flatMap((g) => g.files));
  index = $derived(this.cur ? this.ordered.findIndex((f) => f.file.path === this.cur) : -1);
  comments = $derived.by(() => {
    const n = new Map<string, number>();
    for (const c of this.rv.comments.values()) n.set(c.path, (n.get(c.path) ?? 0) + 1);
    return n;
  });

  /** Makes `path` the file being read: open, and its head at the top of the pane. */
  select(path: string, scroll = true) {
    this.cur = path;
    const st = this.rv.files.get(path);
    if (st && !st.open && !st.file.binary) {
      this.rv.files.set(path, { ...st, open: true });
      if (!st.lines.length && st.total <= PAGE) void this.rv.more(path);
    }
    if (scroll) this.reveal?.(path);
  }
  step(d: number) {
    const list = this.ordered;
    if (!list.length) return;
    const i = this.index < 0 ? (d > 0 ? -1 : list.length) : this.index;
    const j = Math.max(0, Math.min(list.length - 1, i + d));
    this.select(list[j].file.path);
  }
  /** Mark viewed and next: the file being read ticked (and folded), then the next one not viewed yet, round from the top. */
  async viewedNext() {
    const list = this.ordered;
    if (!list.length) return;
    const at = Math.max(0, this.index);
    const here = list[at];
    if (!here.file.viewed) await this.rv.viewed(here.file.path);
    for (let k = 1; k <= list.length; k++) {
      const f = list[(at + k) % list.length];
      if (!this.rv.files.get(f.file.path)?.file.viewed) return this.select(f.file.path);
    }
    this.app.say(WRG.allViewed);
  }
  /** Ctrl+Shift+L: a comment on the file being read, at its first changed line on screen. */
  commentHere() {
    const path = this.cur ?? this.ordered[0]?.file.path;
    const st = path ? this.rv.files.get(path) : undefined;
    if (!path || !st) return;
    if (!st.open) this.select(path);
    const l = st.lines.find((x) => x.kind === 'add') ?? st.lines.find((x) => x.kind === 'del') ?? st.lines.find((x) => x.kind === 'context');
    if (!l) return;
    if (l.kind === 'del' && l.old !== undefined) this.rv.write(path, 'old', l.old);
    else if (l.new !== undefined) this.rv.write(path, 'new', l.new);
  }
  /** The keys while the files column shows. */
  key(k: string) {
    if (!this.rv.columnShown || this.app.layout !== 'computer') return false;
    if (k === 'ArrowDown') this.step(1);
    else if (k === 'ArrowUp') this.step(-1);
    else if (k === 'm') void this.viewedNext();
    else if (k === 'l') this.commentHere();
    else if (k === 'Escape') this.rv.filesOn = false;
    else return false;
    return true;
  }

  /** The hunk whose header is line `i` of the file: its place among the file's hunks and its header's text. */
  hunk(st: FileState, i: number): P.ReviewHunk {
    let n = 0;
    for (let k = 0; k < i; k++) if (st.lines[k].kind === 'hunk') n++;
    return { index: n, header: st.lines[i].text };
  }

  askRevert(path: string, hunk?: P.ReviewHunk) {
    if (this.working) return void this.app.warn(WRG.revertWorking);
    this.asking = hunk ? { path, hunk } : { path };
  }
  /** Reverts as asked; the toast's Undo puts the files back as they were just before. */
  async revert(a: Asking): Promise<Result> {
    const key = a.path + (a.hunk ? `#${a.hunk.index}` : '');
    this.busy = key;
    try {
      const r = await this.app.engine.call('review.revert', { threadId: this.rv.threadId, path: a.path, ...(a.hunk ? { hunk: a.hunk } : {}) });
      const tid = this.rv.threadId;
      this.app.say(WRG.reverted, () => void import('../state/work.svelte').then((m) => m.undoRestore(this.app, tid, r.restore.id)));
      await this.rv.reload();
      return { ok: true };
    } catch (e) {
      return { ok: false, text: e instanceof Error ? e.message : String(e) };
    } finally {
      this.busy = null;
    }
  }
  async stage(path: string, hunk: P.ReviewHunk | undefined, unstage: boolean) {
    const key = path + (hunk ? `#${hunk.index}` : '');
    if (this.busy === key) return;
    this.busy = key;
    try {
      await this.app.engine.call('review.stage', { threadId: this.rv.threadId, path, ...(hunk ? { hunk } : {}), ...(unstage ? { unstage } : {}) });
      this.app.say(hunk ? (unstage ? WRG.unstagedHunk : WRG.stagedHunk) : unstage ? WRG.unstagedFile : WRG.stagedFile);
      // What each hunk has staged is read with its lines: they are read again.
      await this.rv.reload();
      const st = this.rv.files.get(path);
      if (st?.open && st.total <= PAGE) {
        this.rv.files.set(path, { ...st, lines: [], staged: undefined });
        await this.rv.more(path);
      }
    } catch (e) {
      this.app.fail(e);
    } finally {
      this.busy = null;
    }
  }
  /** Commit Staged: the index as it is. */
  async commitStaged(message: string): Promise<Result> {
    this.committing = true;
    try {
      const r = await this.app.engine.call('git.commit', { threadId: this.rv.threadId, message, staged: true });
      this.app.say(WRG.committed(r.commit.short));
      await this.rv.reload();
      return { ok: true };
    } catch (e) {
      return { ok: false, text: e instanceof Error ? e.message : String(e) };
    } finally {
      this.committing = false;
    }
  }
}

const navs = new WeakMap<ReviewView, ReviewNav>();
/** The review's navigation, made once per review, and its keys handed to the app's key handler. */
export function navFor(app: App, rv: ReviewView) {
  let n = navs.get(rv);
  if (!n) {
    const made = new ReviewNav(app, rv);
    navs.set(rv, made);
    rv.onKey = (k) => made.key(k);
    n = made;
  }
  return n;
}
