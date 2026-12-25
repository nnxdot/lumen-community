// A thread's review while it is showing: its files, the lines loaded so far, Viewed, and comments not yet sent.
import { SvelteMap } from 'svelte/reactivity';
import type * as P from '../protocol/types';
import { W } from '../words';
import type { App } from './app.svelte';

export const PAGE = 400;
/** A file opens by itself when its diff is short and it is near the top. */
const AUTO_OPEN_LINES = 200,
  AUTO_OPEN_FILES = 5;

export interface FileState {
  file: P.ReviewFile;
  open: boolean;
  lines: P.DiffLine[];
  total: number;
  loading: boolean;
  /** What of each hunk is staged (review-stage), by the hunk line's place in `lines`. */
  staged?: Map<number, 'all' | 'part'>;
}
export interface Comment {
  key: string;
  path: string;
  line: number;
  side: 'old' | 'new';
  text: string;
}

export const commentKey = (path: string, side: 'old' | 'new', line: number) => `${path}\u0000${side}\u0000${line}`;

export class ReviewView {
  review = $state.raw<P.Review | null>(null);
  files = new SvelteMap<string, FileState>();
  allFiles = $state(false);
  comments = new SvelteMap<string, Comment>();
  /** The line being written about: its key, and the words so far. */
  writing = $state<{ key: string; path: string; line: number; side: 'old' | 'new'; text: string } | null>(null);
  note = $state('');
  error = $state(false);
  /** Round 9: how many panes show this review now, and whether the files column takes the list's place while they do
   *  (until Back). The rest of finding one's way round a review loads with the pane (review/nav.svelte.ts). */
  panes = $state(0);
  filesOn = $state(true);
  /** The pane's keys while the files column shows (J, K, V, C, Esc): true when one was taken. */
  onKey: ((k: string) => boolean) | null = null;
  get columnShown() {
    return this.panes > 0 && this.filesOn && !!this.review?.files.length;
  }

  constructor(
    readonly app: App,
    readonly threadId: string,
  ) {
    // Walked onto by J or K, the list stays: the files take its place when the review is opened by a click or a tap.
    // So does it when the app moved the selection there by itself (the thread before it left the list).
    const byKey = app.lastKey > 0 && app.lastKey === app.lastInput && performance.now() - app.lastKey < 1500;
    this.filesOn = !byKey && app.movedOn !== threadId;
  }

  get viewedCount() {
    let n = 0;
    for (const f of this.files.values()) if (f.file.viewed) n++;
    return n;
  }

  async reload() {
    try {
      const r = await this.app.engine.reviewGet({ threadId: this.threadId });
      const first = !this.review;
      this.review = r;
      const keep = new Set(r.files.map((f) => f.path));
      for (const p of [...this.files.keys()]) if (!keep.has(p)) this.files.delete(p);
      r.files.forEach((f, i) => {
        const had = this.files.get(f.path);
        const changed = !had || had.file.add !== f.add || had.file.del !== f.del || had.file.lines !== f.lines || had.file.staged !== f.staged;
        // A file that changed while open stays open and loads its lines again (round 9: a hunk reverted or staged).
        const open = had ? had.open && !f.viewed && !f.binary : first && i < AUTO_OPEN_FILES && !f.viewed && !f.binary && f.lines <= AUTO_OPEN_LINES;
        const st: FileState = { file: f, open, lines: changed ? [] : (had?.lines ?? []), total: f.lines, loading: false, ...(had && !changed ? { staged: had.staged } : {}) };
        this.files.set(f.path, st);
        if (open && !st.lines.length) void this.more(f.path);
      });
    } catch (e) {
      this.error = true;
      this.app.fail(e);
    }
  }

  async more(path: string) {
    const st = this.files.get(path);
    if (!st || st.loading || st.file.binary) return;
    if (st.lines.length >= st.total && st.lines.length) return;
    this.files.set(path, { ...st, loading: true, open: true });
    try {
      const r = await this.app.engine.reviewLines({ threadId: this.threadId, path, from: st.lines.length, limit: PAGE });
      const cur = this.files.get(path);
      if (!cur) return;
      const staged = new Map(cur.staged);
      for (const h of r.staged ?? []) staged.set(cur.lines.length + h.at, h.staged);
      this.files.set(path, { ...cur, lines: [...cur.lines, ...r.lines], total: r.total, loading: false, staged });
    } catch (e) {
      const cur = this.files.get(path);
      if (cur) this.files.set(path, { ...cur, loading: false });
      this.app.fail(e);
    }
  }

  toggle(path: string) {
    const st = this.files.get(path);
    if (!st) return;
    const open = !st.open;
    this.files.set(path, { ...st, open });
    // A big file stays closed until asked, then loads a page at a time.
    if (open && !st.lines.length && st.total <= PAGE) void this.more(path);
  }

  async viewed(path: string) {
    const st = this.files.get(path);
    if (!st) return;
    const v = !st.file.viewed;
    this.files.set(path, { ...st, file: { ...st.file, viewed: v }, open: v ? false : st.open });
    try {
      await this.app.engine.reviewViewed({ threadId: this.threadId, path, viewed: v });
    } catch (e) {
      const cur = this.files.get(path);
      if (cur) this.files.set(path, { ...cur, file: { ...cur.file, viewed: !v } });
      this.app.fail(e);
    }
  }

  write(path: string, side: 'old' | 'new', line: number) {
    const key = commentKey(path, side, line);
    const had = this.comments.get(key);
    this.writing = { key, path, side, line, text: had?.text ?? '' };
  }
  keep() {
    const w = this.writing;
    if (!w) return;
    const text = w.text.trim();
    if (!text) {
      this.comments.delete(w.key);
      this.writing = null;
      return;
    }
    this.comments.set(w.key, { key: w.key, path: w.path, line: w.line, side: w.side, text });
    this.writing = null;
    const s = this.app.shells.get(this.threadId);
    this.app.say(W.commentAdded(this.app.agentName(s?.agentId)));
  }
  cancel() {
    this.writing = null;
  }

  async send() {
    const comments = [...this.comments.values()].map(({ path, line, side, text }) => ({ path, line, side, text }));
    const note = this.note.trim();
    if (!comments.length && !note) return void this.app.say(W.sendReviewWhy);
    try {
      await this.app.engine.reviewSend({ threadId: this.threadId, comments, ...(note ? { note } : {}) });
      this.comments.clear();
      this.note = '';
      const s = this.app.shells.get(this.threadId);
      this.app.say(W.reviewSent(this.app.agentName(s?.agentId)));
    } catch (e) {
      this.app.fail(e);
    }
  }
}

/** The review a pane shows (one at a time, kept on the app). Here, not on App, so a review's state loads with the
 *  first pane that shows one and not in a computer's first script (round 9, lane fix). */
export function reviewFor(app: App, id: string) {
  if (app.review?.threadId !== id) {
    app.review = new ReviewView(app, id);
    void app.review.reload();
  }
  return app.review;
}
