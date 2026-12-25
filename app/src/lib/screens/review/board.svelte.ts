// Round 28 (lane review, Sam's 111): what the Review page shows and where it is: the board the engine read
// (`review.board`), the tab, the repository chosen in the sidebar, the row open in place, and a pull request's own
// page opened from a row. One for the app; the computer's page, the sidebar, the phone and the Fold share it.
//
// Polling: the board is asked for when Review opens and every five minutes while it shows; the engine keeps what it
// read two minutes and reads GitHub again at most once in twenty seconds, so opening Review often costs nothing.
//
// Round 29 (Sam's 133, "they take so long to load"): the engine gives the board it kept at once (also after a
// restart), `reading` when it reads GitHub again behind it; the page shows the kept board with the read line's own
// quiet state (its age, the Read again key turning) until the `review.board` event brings the new one. The rows that
// changed come in with the list's arrival (`rv.came`, the `.arrive` rise of the Inbox and Threads lists).
import { visibleInterval } from '../../ui/visible-interval';
import { motionOff } from '../../motion/lift';
import type { App } from '../../state/app.svelte';
import type { BoardPage, ReviewBoard } from '../../protocol/types-review';
import type { ErrorBody } from '../../protocol/types';
import type { GhAt } from '../git/gh-ref';
import { lists, needCounts, type Lists, type ReadyThread, type Tab } from './rows';

export const EVERY = 5 * 60_000;

type Problem = 'signed-out' | 'missing' | 'other';

// Keep the shared overview intact. The active list holds just one extra page and
// the cursors needed to go back. All repos take turns so no one repo hides the rest.
export const PAGE = 20;
export function sources(tab: Tab) {
  return (rv.board?.next ?? []).filter((p) =>
    (p.prs ? tab === 'prs' : tab === 'issues') && (!rv.repo || rv.repo.toLowerCase() === p.repo.toLowerCase()));
}

export class BoardPages {
  offset = $state(0);
  busy = $state(false);
  extra = $state.raw<ReviewBoard | null>(null);
  history = $state.raw<BoardPage[][]>([]);
  private version = 0;

  reset() {
    this.version++;
    this.busy = false;
    this.offset = 0;
    this.extra = null;
    this.history = [];
  }

  queue() {
    const last = this.history.at(-1);
    return last ? [...last.slice(1), ...(this.extra?.next ?? [])] : sources(rv.tab);
  }

  async move(app: App, forward: boolean, size: number) {
    if (this.busy) return false;
    if (!this.extra && (forward ? this.offset + PAGE < size : this.offset > 0)) {
      this.offset += forward ? PAGE : -PAGE;
    } else {
      const history = forward ? [...this.history, this.queue()] : this.history.slice(0, -1);
      const page = history.at(-1)?.[0];
      if (!page && forward) return false;
      const version = this.version;
      this.busy = true;
      try {
        const reply = page ? await app.engine.call('review.board', { page: { ...page } }) : null;
        if (version !== this.version) return false;
        this.extra = reply;
        this.history = history;
      } catch (e) {
        if (version === this.version) app.fail(e);
        return false;
      } finally {
        if (version === this.version) this.busy = false;
      }
    }
    rv.open = rv.start = null;
    return true;
  }
}

export const pages = new BoardPages();
export const rv = $state({
  connectors: false,
  board: null as ReviewBoard | null,
  problem: null as Problem | null,
  said: '',
  loading: false,
  tab: 'needs' as Tab,
  /** The repository chosen in the sidebar, `owner/name`; null: all of them. */
  repo: null as string | null,
  /** The row open in place, by its key, and the row whose start box shows. */
  open: null as string | null,
  start: null as string | null,
  /** "N more" unfolded. */
  more: false,
  /** A pull request's own page, opened from a row (Back returns). */
  page: null as GhAt | null,
  /** Round 29: the rows that changed in the board just come, drawn arriving for a moment. */
  came: new Set<string>() as ReadonlySet<string>,
});

/** Round 29: at most this many rows arrive at once (as the Inbox's list: more than three, none moves). */
const CAME_MOST = 3;
let cameT: ReturnType<typeof setTimeout> | undefined;

/** Every row of a board by its key (as rows.ts keys them), with what it shows. */
function rowsOf(b: ReviewBoard | null): Map<string, string> {
  const m = new Map<string, string>();
  if (!b) return m;
  for (const x of b.prs) m.set(`pr:${x.repo}#${x.number}`, JSON.stringify(x));
  for (const x of b.issues) m.set(`issue:${x.repo}#${x.number}`, JSON.stringify(x));
  for (const x of b.alerts) m.set(`alert:${x.repo}#${x.kind}#${x.number}`, JSON.stringify(x));
  return m;
}

/** The keys of the rows new or changed from one board to the next. */
export function changedRows(was: ReviewBoard | null, now: ReviewBoard): string[] {
  if (!was) return [];
  const before = rowsOf(was);
  return [...rowsOf(now)].filter(([k, v]) => before.get(k) !== v).map(([k]) => k);
}

/** A board read: shown, with the rows that changed arriving (never on a first board, under reduced motion or Effects:
 *  Off, for more than three rows, or while the page is hidden). */
function take(b: ReviewBoard) {
  if (rv.board?.at !== b.at || rv.board.login !== b.login) pages.reset();
  const came = rv.board && !motionOff() && !document.hidden ? changedRows(rv.board, b) : [];
  rv.board = b;
  rv.problem = null;
  rv.said = '';
  if (!came.length || came.length > CAME_MOST) return;
  rv.came = new Set(came);
  clearTimeout(cameT);
  cameT = setTimeout(() => (rv.came = new Set()), 400);
}

/** A read that failed: signed out or no gh lets the board go; anything else keeps it, its age saying how old it is. */
function failed(code: string | undefined, text: string) {
  rv.said = text;
  rv.problem = code === 'unavailable' ? (/not signed in/.test(text) ? 'signed-out' : /not installed/.test(text) ? 'missing' : 'other') : 'other';
  if (rv.problem !== 'other') {
    pages.reset();
    rv.board = null;
  }
}

/** Round 29: the read behind the kept board ended (`review.board`). */
function behindEnded(d: { board?: ReviewBoard; error?: ErrorBody }) {
  rv.loading = false;
  if (d.board) take(d.board);
  else if (d.error) failed(d.error.code, d.error.message);
}

let asking: Promise<void> | null = null;
let reading = false;

/** Reads the board (again with `fresh`); a second ask meanwhile shares the first. */
export function loadBoard(app: App, fresh = false): Promise<void> {
  if (asking) return asking;
  if (!app.has('review-board')) return Promise.resolve();
  rv.loading = true;
  asking = app.engine
    .call('review.board', fresh ? { fresh } : {})
    .then((b) => {
      take(b);
      // Round 29: GitHub read again behind the board kept: the read line stays busy until the event comes.
      reading = !!b.reading;
    })
    .catch((e: unknown) => {
      reading = false;
      // Signed out or no gh: what was read belongs to a sign-in that is gone (counts and marks go with it). A read
      // that failed otherwise keeps the last board, its age saying how old it is.
      failed((e as { code?: string })?.code, (e as Error)?.message || String(e));
    })
    .finally(() => {
      rv.loading = reading;
      asking = null;
    });
  return asking;
}

// The sidebar and page can both be mounted. Share the timer and event listener
// as well as in-flight requests so a refresh only processes the board once.
const watchers = new WeakMap<App, { count: number; stop: () => void }>();
export function watchBoard(app: App): () => void {
  let watch = watchers.get(app);
  if (!watch) {
    watch = { count: 0, stop: subscribe(app) };
    watchers.set(app, watch);
  }
  watch.count++;
  return () => {
    if (--watch.count === 0) {
      watchers.delete(app);
      watch.stop();
    }
  };
}

function subscribe(app: App) {
  void loadBoard(app);
  const stopRefresh = visibleInterval(() => void loadBoard(app), EVERY);
  const off = app.engine.listen((f) => {
    if (f.event === 'github' && f.data.status.signIn?.state === 'signed-in') void loadBoard(app, true);
    if (f.event === 'review.board') {
      reading = false;
      behindEnded(f.data);
    }
  });
  return () => {
    stopRefresh();
    off();
  };
}

/** The threads ready to look at, as rows know them. */
export function readyThreads(app: App): ReadyThread[] {
  const out: ReadyThread[] = [];
  for (const id of app.reviewIds) {
    const s = app.shells.get(id);
    if (!s) continue;
    out.push({ id, title: s.title, at: s.updatedAt, agentId: s.agentId, project: s.projectId ? app.project(s.projectId)?.name : undefined });
  }
  return out;
}

export const agentOfThread = (app: App) => (tid: string) => app.shells.get(tid)?.agentId;

/** Every list for the repository chosen. */
export function boardLists(app: App): Lists {
  const byName = new Map<string, string>();
  for (const r of rv.board?.repos ?? []) {
    const p = r.projectId ? app.project(r.projectId) : undefined;
    if (p) byName.set(p.name, r.repo);
  }
  return lists(rv.board, readyThreads(app), rv.repo, agentOfThread(app), (id) => app.agentName(id), (name) => byName.get(name));
}

/** How many things need her in each repository, and in all of them. */
export function sideCounts(app: App): { all: number; by: Map<string, number> } {
  const by = needCounts(rv.board, agentOfThread(app), (id) => app.agentName(id));
  let all = app.reviewIds.length;
  for (const n of by.values()) all += n;
  return { all, by };
}

/** The sidebar's choice: one repository, or all of them. Opening a repository closes a pull request's page. */
export function chooseRepo(app: App, repo: string | null) {
  rv.connectors = false;
  pages.reset();
  rv.repo = repo;
  rv.open = null;
  rv.start = null;
  rv.page = null;
  if (app.sel) app.select(null);
}
