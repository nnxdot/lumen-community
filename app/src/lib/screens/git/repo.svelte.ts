// The Repository place's state (docs/GITHUB.md): which project (or thread's checkout) it shows, which tab, which item
// is open, and what each list holds as last read. One per app; the place reads it, the keys and the links set it.
// Nothing here runs a timer: a list is read when it is shown, after an action, and when the engine says git changed.
import type { App } from '../../state/app.svelte';
import type * as G from '../../protocol/types-github';
import type { GitTab } from './words-git';
import { WG } from './words-git';
import { GhPages } from './gh-pages.svelte';
import './icons';

export type GitItem =
  | { k: 'repo' }
  | { k: 'branch'; name: string }
  | { k: 'commit'; id: string }
  | { k: 'pr'; n: number }
  | { k: 'issue'; n: number }
  | { k: 'stash'; id: string }
  | { k: 'conflicts' };

/** Why a GitHub list is not there: gh missing or signed out, a remote not on GitHub, or the words gh said. */
export type GhProblem = { k: 'missing' | 'signed-out' | 'not-github' | 'other'; text: string };

function ghProblem(e: unknown): GhProblem {
  const text = (e as Error)?.message || String(e);
  const code = (e as { code?: string })?.code;
  if (code === 'unavailable') {
    if (/not signed in/.test(text)) return { k: 'signed-out', text };
    if (/not installed/.test(text)) return { k: 'missing', text };
    if (/not on GitHub/.test(text)) return { k: 'not-github', text };
  }
  return { k: 'other', text };
}

export class Repo {
  projectId = $state<string | null>(null);
  /** Round 16 (ghlinks): any repository on GitHub by its name, for a link's page (gh's methods only). */
  ghRepo = $state<string | null>(null);
  /** A thread's checkout, when opened from a thread (its worktree's branches, its folder). */
  threadId = $state<string | null>(null);
  tab = $state<GitTab>('branches');
  item = $state<GitItem | null>(null);
  /** The phone's page: the list, or the item over it. */
  branches = $state.raw<G.BranchListReply | null>(null);
  history = $state.raw<G.GraphCommit[] | null>(null);
  historyMore = $state(false);
  historyAll = $state(true);
  stashes = $state.raw<G.Stash[] | null>(null);
  prPages = new GhPages('gh.prs');
  issuePages = new GhPages('gh.issues');
  get prs() { return this.prPages.reply?.prs ?? null; }
  get issues() { return this.issuePages.reply?.issues ?? null; }
  prState = $state<G.PrListState>('open');
  issueState = $state<G.PrListState>('open');
  conflicts = $state.raw<G.ConflictsReply | null>(null);
  repoName = $state<string | null>(null);
  /** Why a list could not be read, by tab. */
  problem = $state.raw<Partial<Record<GitTab | 'repo', GhProblem>>>({});
  loading = $state.raw<Partial<Record<GitTab, boolean>>>({});
  showRemote = $state(false);
  /** The pull request page opens its Watch dialog at once (opened from a thread's Watch the pull request…). */
  askWatch = $state(false);
  /** What is being done now (one at a time), for the keys' busy state. */
  doing = $state<string | null>(null);
  constructor(private app: App) {}

  get place(): G.GitPlace {
    if (this.ghRepo) return { repo: this.ghRepo };
    return this.threadId ? { threadId: this.threadId } : { projectId: this.projectId ?? undefined };
  }
  get project() {
    return this.app.project(this.projectId ?? undefined);
  }

  /** Opens the place for a project (or a thread's checkout), at a tab and an item. */
  open(projectId: string, opts: { threadId?: string; tab?: GitTab; item?: GitItem | null } = {}) {
    const same = this.projectId === projectId && this.threadId === (opts.threadId ?? null);
    if (!same) {
      this.branches = this.history = this.stashes = this.conflicts = null;
      this.prPages.reset();
      this.issuePages.reset();
      this.loading = {};
      this.repoName = null;
      this.problem = {};
      this.historyAll = !opts.threadId;
    }
    this.projectId = projectId;
    this.threadId = opts.threadId ?? null;
    if (opts.tab) this.tab = opts.tab;
    this.item = opts.item === undefined ? (same ? this.item : null) : opts.item;
    void this.load(this.tab);
    void this.readConflicts();
  }

  pick(tab: GitTab) {
    this.tab = tab;
    void this.load(tab);
  }

  private setLoading(tab: GitTab, on: boolean) {
    this.loading = { ...this.loading, [tab]: on };
  }
  private setProblem(tab: GitTab | 'repo', p: GhProblem | undefined) {
    const next = { ...this.problem };
    if (p) next[tab] = p;
    else delete next[tab];
    this.problem = next;
  }

  /** Reads a tab's list. */
  async load(tab: GitTab, again = false) {
    if (!this.projectId) return;
    if (tab === 'prs' || tab === 'issues') {
      const pages = tab === 'prs' ? this.prPages : this.issuePages;
      const state = tab === 'prs' ? this.prState : this.issueState;
      if (pages.busy && !again) return;
      this.setLoading(tab, true);
      this.setProblem(tab, undefined);
      await pages.start(this.app, this.place, state, (e) => this.setProblem(tab, ghProblem(e)), again);
      if (pages.reply) this.repoName = pages.reply.repo;
      if (!pages.busy) this.setLoading(tab, false);
      return;
    }
    const was = this.place;
    const still = () => JSON.stringify(was) === JSON.stringify(this.place);
    this.setLoading(tab, true);
    try {
      const e = this.app.engine;
      if (tab === 'branches') {
        const r = await e.call('git.branchList', this.place);
        if (still()) this.branches = r;
      } else if (tab === 'history') {
        if (this.history && !again) return;
        const r = await e.call('git.history', { ...this.place, limit: 100, all: this.historyAll });
        if (still()) [this.history, this.historyMore] = [r.commits, r.more];
      } else if (tab === 'stashes') {
        const r = await e.call('git.stashes', this.place);
        if (still()) this.stashes = r.stashes;
      }
      if (still()) this.setProblem(tab, undefined);
    } catch (err) {
      if (still()) this.setProblem(tab, ghProblem(err));
    } finally {
      this.setLoading(tab, false);
    }
  }

  async more() {
    if (!this.history) return;
    const r = await this.app.engine.call('git.history', { ...this.place, limit: 100, skip: this.history.length, all: this.historyAll });
    this.history = [...this.history, ...r.commits];
    this.historyMore = r.more;
  }

  setHistoryAll(all: boolean) {
    this.historyAll = all;
    this.history = null;
    void this.load('history');
  }

  async readConflicts() {
    if (!this.projectId || !this.app.has('conflicts')) return;
    try {
      this.conflicts = await this.app.engine.call('git.conflicts', this.place);
    } catch {
      this.conflicts = null;
    }
  }

  /** Runs an action, says what went wrong in the tool's words, and reads the lists it changes again. */
  async act<T>(what: string, run: () => Promise<T>, after: GitTab[] = [], done?: string): Promise<T | undefined> {
    if (this.doing) return;
    this.doing = what;
    try {
      const r = await run();
      if (done) this.app.say(done);
      for (const t of after) void this.load(t, true);
      return r;
    } catch (e) {
      this.app.warn((e as Error)?.message || String(e));
      return undefined;
    } finally {
      this.doing = null;
    }
  }

  /** The words for a GitHub list that could not be read, and whether signing in would fix it. */
  ghWords(p: GhProblem, where: string) {
    if (p.k === 'missing') return WG.ghMissing;
    if (p.k === 'signed-out') return WG.ghSignedOut(where);
    if (p.k === 'not-github') return WG.ghNotGithub;
    return p.text;
  }
}

const repos = new WeakMap<App, Repo>();
export function repoOf(app: App): Repo {
  let r = repos.get(app);
  if (!r) repos.set(app, (r = new Repo(app)));
  return r;
}
