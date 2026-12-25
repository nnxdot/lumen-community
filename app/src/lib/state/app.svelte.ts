import { predictionRequest } from '../screens/compose/writing-options.svelte';
// The app's state: what the engine said, kept fine-grained, and what the person is doing.
// Shells are deep reactive objects updated field by field, so a row redraws only what changed. The inbox's lists
// are ordered id arrays moved one id at a time. Full detail exists only for the thread that is showing.
import { keepsDemo, realAgents } from './demo-agent';
import { cue, soundForChange } from '../notify/sounds.svelte';
import { DONE_FOLD, groupOf, groupOrder, isWorking } from '../inbox/groups';
import { groupedOrder } from '../inbox/grouping.svelte';
import { SvelteMap } from 'svelte/reactivity';
import { untrack } from 'svelte';
import { confirmResult } from '../screens/thread/confirmation';
import { AnswerMap } from './answers-fade.svelte';
import type { Engine, EngineStatus } from '../engine/engine';
import * as P from '../protocol/types';
import { EngineError } from '../protocol/types';
import { colourOf, markOf } from '../faces';
import { detectOs, type Os } from '../platform';
import { snoozeTime } from '../time';
// AGENTSETUP.md: each agent's install, update or sign-in, and a sign-in that stopped working.
import { onAgentJob, sayStopped } from './agent-jobs.svelte';
import { W, accessName } from '../words';
import { bucketOf, keyOf, Ordered, type Bucket, type Slot, type ThreadState } from './buckets';
import { LOCAL_PAGE, ThreadView } from './thread.svelte';
import { THREAD_TAIL, ThreadKeep } from './thread-keep';
import type { ReviewView } from './review.svelte';
import { closeTerminalPage, term } from '../terminal/pane.svelte';
import { closePreviewPage, pvPage } from '../preview/open.svelte';
import { closeGhPage, ghDepth } from '../screens/git/gh-links.svelte';
import { addonDepth, closeAddonPage } from '../addons/screens/page.svelte';
import { carryFiles, closeFilesPage, filesDepth } from '../screens/files/open.svelte';
import { closeSidePage, sideDepth } from '../screens/side/pane.svelte';
import { ctx, ctxSheet } from '../context/open.svelte';
import { backHeld, backToHeld } from '../phone/back-stack.svelte';
import { SvelteSet } from 'svelte/reactivity';
import { WF1 } from '../words-filing-first';
import { clearPicks } from './pick.svelte';
import { Scheds } from '../schedules/store.svelte';
import { Spend } from '../screens/spend/store.svelte';
import { modelName as shownName, tidyId } from '../model-name';
import { chosenProjects, without } from './projects-filter';
import { readyOpens, type ReadyOpens } from './ready-opens';
import { same } from './same';
import { byId, modelOf } from './lookup';
import { readyPref, rereadReadyPref } from './ready-pref.svelte';
import { draftKey, findDraft, sendingDraft, sentDraft, syncDraft, unsentDraft } from './drafts.svelte';
import { isFarRefusal } from '../offline/far-error';
/** r17-terms: what a guest is told when it reaches for an agent (the engine's `comments::refusal_words`). */
const guestWords = (owner: string) => `Only ${owner} can send to agents here, because the plans are theirs. You can watch and comment.`;

export type Nav = 'inbox' | 'threads' | 'review' | 'machines' | 'schedules' | 'spend';
export type Tab = 'need' | 'changed' | 'done';
export type View = 'item' | 'thread' | 'new' | 'devices' | 'bots' | 'git';
/** Settings' parts (SETTINGS.md), one showing at a time. */
// Keep 'threads' for Inbox links and 'general' for the default Settings entry point.
export type SettingsTab = 'general' | 'threads' | 'conversations' | 'voice' | 'profile' | 'appearance' | 'spending' | 'agents' | 'projects' | 'devices' | 'keys' | 'about' | 'notifications' | 'memory' | 'account' | 'tools' | 'skills' | 'health' | 'cloud' | 'import' | 'addons';
/** computer: three columns (1,040 px and up); fold: the rail, the list and the detail as two pages (680 to 1,039);
 *  phone: one page at a time (under 680). */
export type Layout = 'computer' | 'fold' | 'phone';
/** The sheets a phone or a Fold raises from the bottom. */
export type Sheet = 'scope' | 'more' | 'new' | 'filter' | 'finish' | 'tmore' | 'comment' | 'forget' | 'memory' | 'writing' | 'usage' | 'rvfiles';
/** A page pushed on a phone: a thread's item (its decision) or its conversation. */
export interface Page {
  id: string;
  view: 'item' | 'thread';
  /** Round 20 (readyview): a ready thread's item page opened by "Review the changes": its review, whatever the
   *  device chose to open such a thread to. */
  review?: boolean;
}
export interface AppOptions {
  /** A phone's app (REMOTE.md): no engine of its own, the computer's through a pairing. */
  client?: boolean;
  /** The computer it is paired with, as the shell said. */
  machineName?: string;
  /** The demo a phone's Connect screen offers: made-up threads, no computer. */
  demo?: boolean;
}
export type Filter = { projectId: string } | { projects: string[] } | { machineId: string } | { tag: string } | null;
/** A row of the Threads list: a project's heading or a thread. Round 9: a heading that folds (`fold`, its key), a
 *  project's folder or the Archived group, with whether it is open. */
export type ThreadRow = { type: 'head'; id: string; projectId?: string; label?: string; n?: number; fold?: string; open?: boolean } | { type: 'row'; id: string };
export interface Toast {
  n: number;
  text: string;
  undo?: () => void;
  /** A problem or a hint rather than something done: the toast shows no tick (polish 28). */
  note?: boolean;
  /** AGENTSETUP.md: the word on `undo`'s key when it does something else ("Sign in"). */
  act?: string;
}
export interface Answered {
  kind: 'request' | 'question' | 'failure';
  text: string;
  pending?: P.Pending;
  next?: boolean;
  /** Round 9, lane cards: drawn in the quiet style of a denial (a plan sent back, a secret not shared, a Skip). */
  quiet?: boolean;
  /** r17-ask: it waits to be sent (offline), so it stays until it goes (answers-fade.svelte.ts). */
  waits?: boolean;
  /** Round 26 (lane thread): how far an Allow reaches, for the receipt line (screens/thread/ReqRecord.svelte). */
  scope?: P.Scope;
}
export interface NewThread {
  fastChoice?: { agent: string; machine?: string; model?: string; id: string };
  projectId?: string;
  agentId: string;
  model?: string;
  effort?: string;
  access: P.Access;
  text: string;
  /** Round 2: a worktree of its own, and files attached in the composer. */
  worktree?: boolean;
  attachments?: string[];
  /** Round 5 (POLISH.md 62): the project whose remembered choices were put on it (state/newpick.ts). */
  picked?: string;
  /** SET.md: the computer it starts on, when it has no project (a project's thread is on the project's computer). */
  machineId?: string;
}

/** REMOTE.md "When the computer is away" (round 9): the offline copy and the outbox, loaded on demand
 *  (offline/away.svelte.ts). What the App asks of it. */
/** One that waits in the outbox, as a thread shows it (offline/outbox.svelte.ts OutEntry). */
export interface OutWaiting {
  sid: string;
  method: string;
  threadId: string;
  machineId?: string;
  state: 'waiting' | 'sending' | 'refused' | 'old';
  maybe?: boolean;
  why?: string;
  text?: string;
  what?: string;
}
export interface AwayHook {
  readonly offline: boolean;
  /** What waits in the outbox for a thread, in order. */
  waitingIn(threadId: string): OutWaiting[];
  live(): void;
  touch(): void;
  status(s: EngineStatus): void;
  open(v: ThreadView, failed: boolean): boolean;
  /** A thread that showed and is left: kept in the copy. */
  keepView(v: ThreadView): void;
  out(method: string, params: Record<string, unknown>, threadId: string, text?: string): Promise<unknown>;
  answer(s: P.ThreadShell, pd: P.Pending, params: P.AnswerRequestParams | P.AnswerQuestionParams): Promise<'ok' | 'waits' | 'no'>;
  answerWaits(s: P.ThreadShell, allow: boolean): string;
  fail(e: unknown): boolean;
  search(query: string, limit: number): P.SearchHit[] | null;
  dispose(): void;
}
/** What the outbox answers for one that waits (offline/outbox.svelte.ts WAITS): a reply is never a string. */
const waits = (r: unknown) => typeof r === 'string';

const deep = <T>(v: T): T => {
  const x = $state(v);
  return x;
};

export class App {
  analytics = $state.raw<import('../analytics/device.svelte').DeviceAnalytics | null>(null);
  readonly os: Os;
  status = $state<EngineStatus>('connecting');
  readonly client: boolean;
  machineName = $state('');
  layout = $state<Layout>('computer');
  /** Round 10 (join): the thread whose conversation is on screen on a computer (set by its RecordKeeper while it is
   *  mounted). An answer given there shows no toast: its quiet record in the chat already says it. */
  chat = $state<string | null>(null);
  /** Which request each thread's picked reach (app.scope) belongs to: a new request starts again at This time. */
  readonly reachFor = new Map<string, string>();
  /** A toast for what was done to `id`'s request or question, unless it is answered in the chat on screen. */
  toldAnswer(id: string, text: string) {
    confirmResult(this, id, this.answers.get(id)?.pending?.id ?? 'retry', text);
  }
  /** The phone's pushed pages, the top one showing; empty shows the list. */
  pstack = $state.raw<Page[]>([]);
  sheet = $state<Sheet | null>(null);
  /** The line a comment sheet is for. */
  commentAt = $state<{ path: string; line: number; side: 'old' | 'new' } | null>(null);
  /** Other devices (REMOTE.md), on a computer whose engine has them. */
  remote = $state.raw<P.RemoteState | null>(null);
  /** SET.md: her devices and computers, on an engine with `set`. */
  set = $state.raw<P.SetState | null>(null);
  info = $state.raw<P.EngineInfo | null>(null);
  machines = $state.raw<P.Machine[]>([]);
  machineWatches = $state.raw<string[]>([]);
  reconnections = $state.raw<Record<string, number>>({});
  watchMachine(id: string) {
    this.machineWatches = this.machineWatches.includes(id) ? this.machineWatches.filter(x => x !== id) : [...this.machineWatches, id];
  }
  private setMachines(next: P.Machine[]) {
    for (const m of next) {
      if (!m.online || !this.machines.some(prev => prev.id === m.id && !prev.online)) continue;
      this.reconnections = {...this.reconnections, [m.id]: (this.reconnections[m.id] ?? 0) + 1};
      if (this.machineWatches.includes(m.id)) {
        this.watchMachine(m.id);
        this.say(m.name + ' is online');
      }
    }
    if (this.iconFailures.size && next.some(m => m.online && !this.machines.find(old => old.id === m.id)?.online)) this.retryIcons();
    this.machines = next;
  }
  agents = $state.raw<P.Agent[]>([]);
  usage = $state.raw<P.Usage[]>([]);
  projects = $state.raw<P.Project[]>([]);
  /** What new threads start with (SETTINGS.md); null from an engine without them. */
  settings = $state.raw<P.Settings | null>(null);
  /** r17-terms: set when this connection is a guest's (`Snapshot.guest`). */
  guest = $state.raw<P.GuestView | null>(null);
  /** The part of Settings that is showing; null while Settings is closed. */
  settingsTab = $state<SettingsTab | null>(null);
  readonly shells = new SvelteMap<string, P.ThreadShell>();
  /** Idle compaction offers dismissed in this session, per thread and last activity. */
  readonly keptContext = new SvelteMap<string, number>();
  /** Round 23: moves with every shell added, changed or gone. A figure over the whole list (a count, the Threads
   *  list's rows) reads this and the shells through peekShells, so it depends on one value rather than on a field of
   *  each of a thousand shells, which Svelte dropped and took again whenever the list's order moved. */
  shellsV = $state(0);
  /** What `f` works out from the shells, again whenever any shell changes (shellsV), without a dependency on each. */
  peekShells<T>(f: () => T): T {
    void this.shellsV;
    return untrack(f);
  }
  /** Round 2 (PROTOCOL-2.md): saved prompts once asked for, and each project's git state once known. */
  prompts = $state.raw<P.SavedPrompt[] | null>(null);
  /** SCHEDULES.md: the schedules, once asked for. */
  readonly schedules = new Scheds(() => this.engine);
  /** PROTOCOL-2.md "Spend and budgets": the month's report and each thread's figures, once asked for. */
  readonly spend = new Spend(() => this.engine, (t) => this.say(t, undefined, true), (id) => this.projects.find((p) => p.id === id)?.name);
  readonly git = new SvelteMap<string, P.GitState>();

  // the inbox's lists, newest first
  need = $state.raw<string[]>([]);
  changed = $state.raw<string[]>([]);
  done = $state.raw<string[]>([]);
  all = $state.raw<string[]>([]);
  working = $state(0);

  // what the person is doing
  nav = $state<Nav>('inbox');
  tab = $state<Tab>('need');
  filter = $state<Filter>(null);
  /** The Threads list's state chip (POLISH.md 39), kept while the app is open. */
  threadState = $state<ThreadState | null>(null);
  /** buckets.ts's stateOf, given by the chips when they load (before any can be chosen), so it is not in the first
   *  script. */
  stateOf: ((s: P.ThreadShell) => ThreadState | null) | null = null;
  sel = $state<string | null>(null);
  view = $state<View>('item');
  side = $state(true);
  sideOverlay = $state(false);
  /** BOTS.md: the Bots page's own Back (a bot to the list) while it shows, and how many steps it holds. */
  botsBack?: () => boolean;
  botsDepth = $state(0);
  /** GITHUB.md: the Repository place's Back (an item to its lists) and how deep a phone is in it. */
  gitBack?: () => boolean;
  gitDepth = $state(0);
  menu = $state(false);
  toast = $state<Toast | null>(null);
  newThread = $state<NewThread | null>(null);
  /** Round 25 (lane draft): New thread shows where threads show (a computer's thread pane, a page on a phone and the
   *  Fold's right page). Gone elsewhere, what was typed stays: a draft in the lists (state/drafts.svelte.ts). */
  newOpen = $state(false);
  /** The draft newThread is kept as (state/drafts.svelte.ts); a new one each time New thread starts afresh. */
  newKey = $state<string | null>(null);
  /** Round 26 (lane composer, Sam's 54): a thread is being started; more presses of Start (or Enter) start no more. */
  creating = $state(false);
  /** Round 26 (Sam's 54): the messages on their way, by thread and words: the same words pressed again go once. */
  private sendingNow = new Set<string>();
  /** The answered row keeps its place in Needs you until the selection moves on. */
  held = $state<string | null>(null);
  /** What the person picked on a request or question before answering, by thread. */
  scope = new SvelteMap<string, P.Scope>();
  choice = new SvelteMap<string, string>();
  /** Round 9, lane cards: what the person typed beside Deny ("what to do instead"; a plan's changes), by thread. */
  notes = new SvelteMap<string, string>();
  /** The answer the person gave, by thread, shown where the keys were. */
  answers = new AnswerMap<Answered>();
  lastInput = 0;
  /** The thread the app moved the selection to by itself (the one selected left the list, a place's first row, the
   *  first open), not one she opened: its review opens with the list kept, as one walked onto by J or K does (round 9:
   *  the files take the list's place when she opens a review by a click or a tap). */
  movedOn: string | null = null;
  /** When a key was last pressed: what a key caused never moves (UI-RULES.md 1.9). */
  lastKey = 0;
  focusComposer = $state(0);
  /** The app's clock to the second, for what counts seconds ("41s in", "Working · 1m 02s", a countdown). */
  now = $state(Date.now());
  /** Round 23 (R23-PERF.md 5): the clock for ages ("now", "6m", "2h", "yesterday"), which show minutes at best. It
   *  moves with `now` when a minute has passed since it last moved, so the 1 Hz tick redraws only what counts seconds;
   *  an age is at most a minute behind, as one on an idle screen always was until something happened. */
  minute = $state(Date.now());

  detail = $state.raw<ThreadView | null>(null);
  /** Round 29 (lane phone, 141): the last threads she left, drawn at once when she goes back (state/thread-keep.ts). */
  readonly kept = new ThreadKeep();
  readonly pendingDrafts = new Map<string, ThreadView['composer']>();
  /** REMOTE.md (round 9): the offline copy and the outbox, once loaded. */
  away = $state.raw<AwayHook | null>(null);
  review = $state.raw<ReviewView | null>(null);
  /** Round 20 (readyview): the review asked for by its key ("Review the changes") on a computer or a Fold, so the item
   *  shows its changes whatever the device chose; counted, so a review already showing goes back to its changes. Cleared
   *  when the selection is made again. */
  reviewAsk = $state.raw<{ id: string; n: number } | null>(null);

  private slots = new Map<string, Slot>();
  /** The threads whose run is working, kept with each shell (round 23: `working` without a scan of every shell). */
  private workingIds = new Set<string>();
  private approvalIds = new Set<string>();
  get approvalCount() { void this.shellsV; return this.approvalIds.size; }
  private ordered: Record<'need' | 'changed' | 'done' | 'all', Ordered> = { need: new Ordered(), changed: new Ordered(), done: new Ordered(), all: new Ordered() };
  private dirty = new Set<keyof App['ordered']>();
  private seq = -1;
  private buffer: P.EventFrame[] | null = [];
  private toastTimer: ReturnType<typeof setTimeout> | undefined;
  private tick: ReturnType<typeof setInterval> | undefined;
  private off: (() => void)[] = [];

  constructor(
    readonly engine: Engine,
    search: URLSearchParams = new URLSearchParams(),
    opts: AppOptions = {},
  ) {
    this.os = detectOs(search);
    this.client = !!opts.client;
    this.machineName = opts.machineName ?? '';
    this.demo = !!opts.demo;
    rereadReadyPref();
  }
  readonly demo: boolean;

  // ---------- connecting ----------
  async connect() {
    // REMOTE.md (round 9): the offline copy and the outbox. A phone loads them beside its first connection (the copy
    // shows before it); a computer, whose own engine is there, a little after its first content, or at its first send.
    if (!this.demo) {
      if (this.client) void this.loadAway();
      else this.awayTimer = setTimeout(() => void this.loadAway(), 3000);
    }
    this.off.push(this.engine.listen((f) => this.onEvent(f)));
    this.off.push(
      this.engine.onStatus((s) => {
        const was = this.status;
        if (s !== 'open') {
          // An outstanding sync belongs to the previous socket. Its sequence
          // numbers and subscriptions are invalid, even if its reply arrives.
          this.connection++;
          this.openTicket++;
          this.syncing = null;
          this.buffer = null;
          clearTimeout(this.syncTimer);
        }
        this.status = s === 'open' ? (this.info ? 'open' : 'connecting') : s;
        this.away?.status(s);
        // A phone shows its own page for a computer it cannot reach; a toast is for a computer's engine.
        if (s === 'closed' && was === 'open' && !this.client && Date.now() >= this.nextEngineNotice) {
          this.nextEngineNotice = Date.now() + 30_000;
          this.warn(W.engineGone);
        }
        // After a reconnect or an engine restart: hello, sync and open again what shows, as at the start.
        if (s === 'open' && was !== 'open') void this.resync();
      }),
    );
    await this.resync();
  }
  private nextEngineNotice = 0;
  private connection = 0;
  private openTicket = 0;
  private recovery = new Map<string, ReturnType<typeof setTimeout>>();
  private cancelRecovery() {
    for (const timer of this.recovery.values()) clearTimeout(timer);
    this.recovery.clear();
  }
  private missing?: { view: ThreadView; entry: string };
  private retryDelay = 0;

  // A silent subscription failure can leave a cached transcript looking live.
  // Recover by reading the tail, never by resubmitting an acknowledged send.
  private checkTail(v: ThreadView, reason: 'send' | 'open' | 'gap' | 'status' | 'start', delay: number, needed: () => boolean) {
    const ticket = this.openTicket;
    clearTimeout(this.recovery.get(reason));
    this.recovery.set(reason, setTimeout(() => {
      this.recovery.delete(reason);
      if (this.disposed || ticket !== this.openTicket || this.detail !== v || v.closed ||
          this.sel !== v.id || this.status !== 'open' || !needed()) return;
      void this.showSelected(true);
    }, delay));
  }

  missingReply(v: ThreadView, entry: string) {
    if (this.missing?.view === v && this.missing.entry === entry) return;
    this.missing = { view: v, entry };
    this.checkTail(v, 'gap', 100, () => !v.entries.some(e => e.id === entry));
  }

  private retryOpen(v: ThreadView, error: unknown) {
    if (isFarRefusal(error) || (error instanceof EngineError && !['unavailable', 'internal'].includes(error.code))) return;
    this.retryDelay = Math.min(30_000, this.retryDelay * 2 || 1000);
    this.checkTail(v, 'open', this.retryDelay, () => true);
  }
  private syncing: Promise<void> | null = null;
  private syncTimer: ReturnType<typeof setTimeout> | undefined;
  private syncLater = 0;
  /** A resync that failed while the connection is up, tried again in 1, 2, 4… up to 30 s (none while closed: the
   *  next 'open' resyncs). */
  private syncAgain() {
    if (this.status === 'closed' || this.status === 'removed' || this.status === 'unpaired' || this.disposed) return;
    clearTimeout(this.syncTimer);
    this.syncLater = Math.min(30_000, this.syncLater ? this.syncLater * 2 : 1000);
    this.syncTimer = setTimeout(() => void this.resync(), this.syncLater);
  }
  /** One resync at a time: a status that says open while one runs joins it. */
  private resync() {
    const connection = this.connection;
    this.syncing ??= this.doResync(connection).finally(() => {
      if (connection === this.connection) this.syncing = null;
    });
    return this.syncing;
  }
  private async doResync(connection: number) {
    const reconnect = !!this.info;
    this.buffer = [];
    let snap: P.Snapshot;
    try {
      // The transports say hello with the token themselves; this one only reads what the engine is.
      const hello = await this.engine.hello({ token: '', client: { name: 'lumen-next-app', version: '0.1.0' } });
      if (connection !== this.connection || this.disposed) return;
      this.info = hello.engine;
      snap = await this.engine.sync();
      if (connection !== this.connection || this.disposed) return;
    } catch {
      if (connection !== this.connection || this.disposed) return;
      // The connection went again; the next 'open' starts over. Round 16 (recover): or the engine didn't answer on a
      // connection still up, which no 'open' would follow: then it is tried again by itself, further apart each time.
      this.buffer = null;
      this.syncAgain();
      return;
    }
    this.syncLater = 0;
    clearTimeout(this.syncTimer);
    this.apply(snap);
    this.status = 'open';
    const queued = this.buffer ?? [];
    this.buffer = null;
    for (const f of queued) this.onEvent(f);
    for (const draft of this.pendingDrafts.values()) draft.reconnect();
    this.away?.live();
    if (reconnect && this.client && !this.guest) {
      void import('../agents-there/store.svelte').then(m => {
        if (!this.disposed && this.status === 'open') m.refreshUpdates(this);
      });
    }
    if (!this.client && snap.engine.features.includes('remote')) void this.loadRemote();
    // The account (ACCOUNT.md): its state and its event, loaded apart from the first script.
    if (snap.engine.features.includes('account')) void import('../account/account.svelte').then((m) => m.watchAccount(this));
    if (snap.engine.features.includes('set')) void this.engine.call('set.get', {}).then((s) => (this.set = s), () => (this.set = null));
    if (this.sel && !this.shells.has(this.sel)) this.sel = null;
    if (this.layout === 'phone') {
      // A phone selects nothing by itself: opening a thread marks it read, and no page is showing.
      this.pstack = this.pstack.filter((x) => this.shells.has(x.id));
      if (!this.pstack.length) this.sel = null;
    } else if (!this.sel) this.movedOn = this.sel = this.listOrder()[0] ?? null;
    await this.showSelected(true);
    if (connection !== this.connection || this.disposed) return;
    if (this.review) void this.review.reload();
    // SCHEDULES.md: the list, for the sidebar's count; after what shows, and waited for so a resync ends settled.
    if (snap.engine.features.includes('schedules')) await this.schedules.load();
    this.spend.resynced();
  }
  private awayLoad: Promise<unknown> | null = null;
  private awayTimer: ReturnType<typeof setTimeout> | undefined;
  private disposed = false;
  private loadAway() {
    clearTimeout(this.awayTimer);
    this.awayLoad ??= import('../offline/away.svelte').then((m) => (this.disposed ? null : m.startAway(this))).catch(() => null);
    return this.awayLoad;
  }
  /** Round 18 (fixa): what lives outside this app's own screens (the picture viewer on the page's body) goes with it. */
  whenGone(f: () => void) {
    this.off.push(f);
  }
  dispose() {
    this.analytics?.dispose();
    this.disposed = true;
    this.cancelRecovery();
    for (const timer of this.iconRetries.values()) clearTimeout(timer);
    this.iconRetries.clear();
    clearTimeout(this.awayTimer);
    clearTimeout(this.syncTimer);
    this.away?.dispose();
    this.off.forEach((f) => f());
    clearInterval(this.tick);
    clearTimeout(this.toastTimer);
    this.engine.close();
  }

  /** REMOTE.md (round 9): the offline copy's lists, shown until the computer answers. Nothing counts time meanwhile. */
  showCopy(s: P.Snapshot) {
    this.apply(s);
    this.working = 0;
    this.clock();
  }
  private apply(s: P.Snapshot) {
    this.seq = s.seq;
    this.info = s.engine;
    this.setMachines(s.machines);
    this.agents = realAgents(s.agents, keepsDemo(this));
    this.usage = s.usage;
    this.settings = s.settings ?? null;
    // r17-terms: a guest's connection watches and comments; only the owner sends to agents.
    this.guest = s.guest ?? null;
    this.projects = [...s.projects].sort((a, b) => a.order - b.order);
    this.shells.clear();
    this.slots.clear();
    this.workingIds.clear();
    this.approvalIds.clear();
    this.shellsV++;
    for (const k of Object.keys(this.ordered) as (keyof App['ordered'])[]) this.ordered[k].clear();
    for (const t of s.threads) this.putShell(t, false);
    this.publish(true);
    this.countWorking(true);
  }

  // ---------- events ----------
  private onEvent(f: P.EventFrame) {
    if (this.buffer) return void this.buffer.push(f);
    if (f.seq <= this.seq) return;
    this.seq = f.seq;
    this.away?.touch();
    switch (f.event) {
      case 'shell': {
        // Shells are broadcast even when a thread subscription is lost.
        // Give the accompanying entry/queue frames time to arrive before
        // reconciling a disagreement, including work started on another device.
        const next = f.data.thread;
        const v = this.detail;
        if (v?.id === next.id && v.loaded && !this.syncing) {
          const prev = this.shells.get(next.id);
          // A short turn can already be idle by the status check. Preserve
          // evidence of its start even if the final shell arrives immediately.
          if (prev?.run === 'idle' && next.run === 'working' && v.lastAgent?.state !== 'working') {
            const before = v.lastAgent?.id;
            this.checkTail(v, 'start', 800, () => v.lastAgent?.id === before && v.lastAgent?.state !== 'working');
          }
          if (prev?.run !== next.run || prev?.queued !== next.queued) {
            this.checkTail(v, 'status', 800, () => {
              const shell = this.shells.get(v.id);
              if (!shell) return false;
              const active = v.lastAgent?.state === 'working';
              return shell.queued !== v.queue.length || (shell.run === 'working' && !active)
                || ((shell.run === 'idle' || shell.run === 'failed') && active);
            });
          }
        }
        if (!this.syncing && this.status === 'open') soundForChange(this.shells.get(f.data.thread.id), f.data.thread);
        this.putShell(f.data.thread, true);
        this.publish();
        this.countWorking();
        break;
      }
      case 'shell.gone':
        this.dropShell(f.data.id);
        this.publish();
        this.countWorking();
        break;
      case 'project': {
        const p = f.data.project;
        const rest = this.projects.filter((x) => x.id !== p.id);
        this.projects = [...rest, p].sort((a, b) => a.order - b.order);
        break;
      }
      case 'project.gone':
        this.projects = this.projects.filter((x) => x.id !== f.data.id);
        { const left = without(this.filter, f.data.id); if (left !== undefined) this.filter = left; }
        break;
      case 'machines':
        this.setMachines(f.data.machines);
        break;
      case 'agents':
        this.agents = realAgents(f.data.agents, keepsDemo(this));
        sayStopped(this, this.agents);
        break;
      case 'agent.job':
        onAgentJob(f.data.job);
        break;
      case 'usage':
        this.usage = f.data.usage;
        break;
      case 'remote':
        this.remote = f.data.remote;
        break;
      case 'set':
        this.set = f.data.set;
        break;
      case 'prompts':
        this.prompts = f.data.prompts;
        break;
      case 'git':
        this.git.set(f.data.projectId, f.data.git);
        break;
      case 'settings':
        this.settings = f.data.settings;
        break;
      case 'schedule':
      case 'schedule.gone':
      case 'schedules.paused':
        this.schedules.onEvent(f);
        break;
      case 'spend':
        this.spend.onEvent(f.data);
        break;
      default: {
        const d = this.detail;
        if (d && 'threadId' in f.data && f.data.threadId === d.id) d.onEvent(f);
        if (f.event === 'review' && this.review?.threadId === f.data.threadId) void this.review.reload();
      }
    }
  }

  private putShell(t: P.ThreadShell, live: boolean) {
    const had = this.shells.get(t.id);
    if (had) {
      // Field by field: a row redraws only what changed.
      for (const k of Object.keys(t) as (keyof P.ThreadShell)[]) if (!same(had[k], t[k])) (had as unknown as Record<string, unknown>)[k] = t[k];
      for (const k of Object.keys(had) as (keyof P.ThreadShell)[]) if (!(k in t)) delete (had as unknown as Record<string, unknown>)[k];
    } else this.shells.set(t.id, deep({ ...t }));
    if (t.run === 'working') this.workingIds.add(t.id);
    else this.workingIds.delete(t.id);
    if (t.attention.kind==='request') this.approvalIds.add(t.id);
    else this.approvalIds.delete(t.id);
    this.shellsV++;
    this.place(t, live);
  }
  private place(t: P.ThreadShell, live: boolean) {
    const old = this.slots.get(t.id);
    let bucket: Bucket = bucketOf(t);
    // A held row stays in Needs you until the selection moves on.
    if (live && this.held === t.id && old?.bucket === 'need') bucket = 'need';
    const key = bucket === 'need' && old?.bucket === 'need' && this.held === t.id ? old.key : keyOf(bucket, t);
    const allKey = t.updatedAt;
    const oldAll = old ? (this.slots.get('all:' + t.id)?.key ?? 0) : null;
    if (!old || old.bucket !== bucket || old.key !== key) {
      if (old && old.bucket in this.ordered) {
        this.ordered[old.bucket as 'need'].remove(t.id, old.key);
        this.dirty.add(old.bucket as 'need');
      }
      if (bucket in this.ordered) {
        this.ordered[bucket as 'need'].insert(t.id, key);
        this.dirty.add(bucket as 'need');
      }
      this.slots.set(t.id, { bucket, key });
    }
    if (oldAll !== allKey) {
      if (oldAll !== null) this.ordered.all.remove(t.id, oldAll);
      this.ordered.all.insert(t.id, allKey);
      this.slots.set('all:' + t.id, { bucket: 'none', key: allKey });
      this.dirty.add('all');
    }
  }
  private dropShell(id: string) {
    const old = this.slots.get(id);
    if (old && old.bucket in this.ordered) {
      this.ordered[old.bucket as 'need'].remove(id, old.key);
      this.dirty.add(old.bucket as 'need');
    }
    const a = this.slots.get('all:' + id);
    if (a) {
      this.ordered.all.remove(id, a.key);
      this.dirty.add('all');
    }
    this.slots.delete(id);
    this.slots.delete('all:' + id);
    this.shells.delete(id);
    this.keptContext.delete(id);
    this.workingIds.delete(id);
    this.approvalIds.delete(id);
    this.shellsV++;
    if (this.pstack.some((x) => x.id === id)) {
      this.pstack = this.pstack.filter((x) => x.id !== id);
      this.sheet = null;
      const top = this.pstack.at(-1);
      this.sel = top?.id ?? null;
      if (top) this.view = top.view;
      void this.showSelected();
    } else if (this.sel === id) {
      this.movedOn = this.sel = this.layout === 'phone' ? null : (this.listOrder()[0] ?? null);
      void this.showSelected();
    }
  }
  private publish(all = false) {
    for (const k of all ? (['need', 'changed', 'done', 'all'] as const) : [...this.dirty]) this[k] = [...this.ordered[k].ids];
    this.dirty.clear();
  }
  private countWorking(sync = false) {
    const n = this.workingIds.size;
    const changed = !!n !== !!this.working;
    this.working = n;
    // Status bursts already update their rows. Only start/stop the clock at a working boundary.
    if (sync || changed) this.clock();
    else if (!n && Date.now() - this.minute >= 60_000) this.tickClock();
  }

  /** The clock's one tick: `now` to the second, `minute` once a minute has passed (round 23). */
  tickClock(t = Date.now()) {
    this.now = t;
    if (t - this.minute >= 60_000 || t < this.minute) this.minute = t;
  }
  /** A clock for ages and "41s in": it ticks only while an agent works and the window shows. */
  clock() {
    this.tickClock();
    const want = this.working > 0 && typeof document !== 'undefined' && !document.hidden;
    if (want && !this.tick) this.tick = setInterval(() => this.tickClock(), 1000);
    if (!want && this.tick) {
      clearInterval(this.tick);
      this.tick = undefined;
    }
  }

  // ---------- reading ----------
  /** The engine has this part (PROTOCOL-2.md's feature names); a part is shown only then. */
  has(f: string) {
    return !!this.info?.features.includes(f);
  }
  // Round 23: by id from a map made once for each list the engine sends, where each row and message used to scan it.
  readonly #agentsById = $derived(byId(this.agents));
  readonly #projectsById = $derived(byId(this.projects));
  readonly #machinesById = $derived(byId(this.machines));
  agent(id: string | undefined) {
    return id === undefined ? undefined : this.#agentsById.get(id);
  }
  agentName(id: string | undefined) {
    return this.agent(id)?.name ?? (id ? id.replace(/^acp:/, '') : 'The agent');
  }
  face(id: string | undefined) {
    const a = this.agent(id) ?? (id ? { id, name: id.replace(/^acp:/, ''), mark: '' } : undefined);
    return { mark: markOf(a), colour: colourOf(a) };
  }
  project(id: string | undefined) {
    return id ? this.#projectsById.get(id) : undefined;
  }
  /** ICONS.md: a bot keeps a round face and the bot label; an agent has no picture, only its name and its mark. */
  isBot(agentId: string | undefined) {
    return !!this.agent(agentId)?.bot;
  }
  /** ICONS.md: each project's icon as a data: URL (the app's pages allow images from data: only), by id and version.
   *  Asked for once when first shown; a new version is asked for again and the old one let go. */
  private readonly iconUrls = new SvelteMap<string, string>();
  private readonly iconAsked = new Set<string>();
  private readonly iconFailures = new Map<string, number>();
  private readonly iconRetries = new Map<string, ReturnType<typeof setTimeout>>();

  // A peer's projects can arrive before its connection. A failed fetch must not
  // hide a picked icon for the entire lifetime of the window.
  private retryIcons() {
    for (const key of this.iconFailures.keys()) {
      clearTimeout(this.iconRetries.get(key));
      this.iconRetries.delete(key);
      this.iconUrls.delete(key);
    }
    this.iconFailures.clear();
  }
  projectIconUrl(p: P.Project): string | undefined {
    if (!p.icon) return undefined;
    const key = `${p.id}:${p.icon.v}`;
    const have = this.iconUrls.get(key);
    if (have !== undefined) return have || undefined;
    if (this.disposed || this.status !== 'open' || this.machine(p.machineId)?.online === false || this.iconAsked.has(key)) return;
    this.iconAsked.add(key);
    void this.engine.call('project.icon', { id: p.id }).then((r) => {
      if (this.disposed || this.project(p.id)?.icon?.v !== r.v) return;
      if (!r.data || (r.mime !== 'image/png' && r.mime !== 'image/svg+xml')) return;
      for (const k of [...this.iconUrls.keys()]) if (k.startsWith(p.id + ':')) this.iconUrls.delete(k);
      this.iconFailures.delete(key);
      this.iconUrls.set(`${p.id}:${r.v}`, `data:${r.mime};base64,${r.data}`);
    }).catch(() => {
      if (this.disposed || this.project(p.id)?.icon?.v !== p.icon?.v) return;
      this.iconUrls.set(key, '');
      const failures = this.iconFailures.get(key) ?? 0;
      this.iconFailures.set(key, failures + 1);
      const delay = [500, 2000, 8000][failures];
      if (delay) this.iconRetries.set(key, setTimeout(() => {
        this.iconRetries.delete(key);
        if (!this.iconUrls.get(key)) this.iconUrls.delete(key);
      }, delay));
    }).finally(() => this.iconAsked.delete(key));
    return undefined;
  }
  machine(id: string | undefined) {
    return id ? this.#machinesById.get(id) : undefined;
  }
  modelName(agentId: string, model?: string, source?: P.Agent) {
    if (!model) return undefined;
    const m = modelOf(source ?? this.agent(agentId), model);
    // Round 18 (Sam's 02): an id its agent's list doesn't hold (a reply's, kept from an older list) is named too.
    return m ? shownName(m) : tidyId(model);
  }
  accessWord(a: P.Access) {
    return accessName(a);
  }
  passes(id: string) {
    const f = this.filter;
    if (!f) return true;
    const s = this.shells.get(id);
    if (!s) return false;
    if ('tag' in f) return !!s.tags?.includes(f.tag);
    if ('projects' in f) return !!s.projectId && f.projects.includes(s.projectId);
    return 'projectId' in f ? s.projectId === f.projectId : s.machineId === f.machineId;
  }
  // Round 23: the counts and the review's ids are worked out once for each change to what they read, where each place
  // that showed them scanned the lists again on every read.
  readonly #needCount = $derived(this.need.filter((id) => id !== this.held || bucketOf(this.shells.get(id)!) === 'need').length);
  readonly #unreadCount = $derived.by(() => {
    const need = this.need,
      changed = this.changed;
    return this.peekShells(() => {
      let n = 0;
      for (const id of need) if (this.shells.get(id)?.unread) n++;
      for (const id of changed) if (this.shells.get(id)?.unread) n++;
      return n;
    });
  });
  readonly #reviewIds = $derived.by(() => {
    const changed = this.changed;
    return this.peekShells(() => changed.filter((id) => this.shells.get(id)?.attention.kind === 'review'));
  });
  readonly #liveCount = $derived.by(() => {
    const all = this.all;
    return this.peekShells(() => {
      let n = 0;
      for (const id of all) if (!this.shells.get(id)?.archived) n++;
      return n;
    });
  });
  get needCount() {
    return this.#needCount;
  }
  get unreadCount() {
    return this.#unreadCount;
  }
  get phone() {
    return this.layout === 'phone';
  }
  // The board loads lazily. Before a GitHub result is available, avoid displaying
  // the Inbox's ready-thread count as if it were the count of GitHub items.
  reviewNeeds = $state<number | null>(null);
  get reviewCount() {
    return this.has('review-board') ? this.reviewNeeds ?? 0 : this.reviewIds.length;
  }
  get reviewIds() {
    return this.#reviewIds;
  }
  /** The rows in the order J and K walk them. */
  listOrder(): string[] {
    // GitHub Review owns its row selection. Inbox navigation, layout changes and sync must
    // never choose a conversation on behalf of the board.
    if (this.nav === 'review' && this.has('review-board')) return [];
    // Round 27 (Sam's 74): a place grouped other than its own way walks its rows as drawn (inbox/grouping.svelte.ts).
    if (this.inboxSubset) return this.inboxSubset;
    if (this.nav === 'inbox' && this.inboxScope === 'All') return groupedOrder(this) ?? this.#threadOrder;
    const go = groupedOrder(this);
    if (go) return go;
    if (this.nav === 'machines' || this.nav === 'schedules' || this.nav === 'spend') return [];
    // Round 10: a project chosen in the computer's picker filters the Inbox and Review as the list shows them.
    const f = (ids: string[]) => (this.filter ? ids.filter((id) => this.passes(id)) : ids);
    if (this.nav === 'review') return f(this.reviewIds);
    // Round 26 (Sam's 31): one list grouped by state, as the list draws it (inbox/groups.ts).
    return groupOrder({ need: f(this.need), changed: f(this.changed), done: f(this.done) }, (id) => isWorking(this.shells.get(id)), (id) => !!this.shells.get(id)?.pinned, this.flipped.has(DONE_FOLD));
  }
  /** The Threads list: every thread, grouped by project in the sidebar's order, newest first in each. Worked out once
   *  for each change to what it reads, not on every J and K: a press asks for the order, and over 1,000 threads
   *  building it again was about 0.4 ms of each press (round 7). Callers only read it. */
  threadRows(): ThreadRow[] {
    return this.#threadRows;
  }
  readonly #threadRows = $derived.by(() => this.buildThreadRows());
  readonly #threadOrder = $derived(this.#threadRows.filter((r) => r.type === 'row').map((r) => r.id));
  /** Round 9: the folding headings turned from how they start (a folder starts open, the Archived group closed), kept
   *  while the app is open. */
  readonly flipped = new SvelteSet<string>();
  /** The Threads list's count by All (round 9: what is archived is counted in its own group). */
  get liveCount() {
    return this.#liveCount;
  }
  private buildThreadRows(): ThreadRow[] {
    // Round 23: what it depends on read here (the list, the filter passes() reads, the chip, the projects' order, the
    // folds); the shells through peekShells.
    const all = this.all;
    const st = this.threadState;
    void this.filter;
    const projects = this.projects;
    const flipped = new Set(this.flipped);
    return this.peekShells(() => this.threadRowsOf(all, st, projects, flipped));
  }
  private threadRowsOf(all: string[], st: ThreadState | null, projects: P.Project[], flipped: Set<string>): ThreadRow[] {
    const groups = new Map<string, string[]>();
    const pinned: string[] = [];
    const archived: string[] = [];
    for (const id of all) {
      if (!this.passes(id)) continue;
      // Round 9: the archived go last in a group of their own, which a state chip leaves out.
      if (this.shells.get(id)?.archived) {
        if (!st) archived.push(id);
        continue;
      }
      if (st && this.stateOf?.(this.shells.get(id)!) !== st) continue;
      // Pinned threads come first, in a group of their own.
      if (this.shells.get(id)?.pinned) {
        pinned.push(id);
        continue;
      }
      const p = this.shells.get(id)?.projectId ?? '';
      const g = groups.get(p);
      if (g) g.push(id);
      else groups.set(p, [id]);
    }
    const order = [...projects.map((p) => p.id), ''];
    const rows: ThreadRow[] = [];
    if (pinned.length) {
      rows.push({ type: 'head', id: 'h:pinned', label: W.pinned });
      for (const id of pinned) rows.push({ type: 'row', id });
    }
    for (const p of order) {
      const g = groups.get(p);
      if (!g) continue;
      groups.delete(p);
      // A project's group says how many threads it holds (POLISH.md 19), as the list shows them.
      rows.push({ type: 'head', id: 'h:' + p, ...(p ? { projectId: p } : {}), n: g.length });
      this.foldered(rows, p, g, flipped);
    }
    // Projects the list no longer has.
    for (const [p, g] of groups) {
      rows.push({ type: 'head', id: 'h:' + p, projectId: p, n: g.length });
      this.foldered(rows, p, g, flipped);
    }
    if (archived.length) {
      const open = flipped.has('arch');
      rows.push({ type: 'head', id: 'h:arch', label: WF1.archived, n: archived.length, fold: 'arch', open });
      if (open) for (const id of archived) rows.push({ type: 'row', id });
    }
    return rows;
  }
  /** Round 9 (SHELL-08): a project's threads, those in its folders first under each folder's heading (by name, as
   *  people read them), then the rest. */
  private foldered(rows: ThreadRow[], p: string, g: string[], flipped: ReadonlySet<string>) {
    const by = new Map<string, string[]>();
    const loose: string[] = [];
    for (const id of g) {
      const f = p ? this.shells.get(id)?.folder : undefined;
      if (!f) loose.push(id);
      else if (by.has(f)) by.get(f)!.push(id);
      else by.set(f, [id]);
    }
    for (const f of [...by.keys()].sort((a, b) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' }))) {
      const ids = by.get(f)!;
      const key = `f:${p}:${f}`;
      const open = !flipped.has(key);
      rows.push({ type: 'head', id: 'h:' + key, projectId: p, label: f, n: ids.length, fold: key, open });
      if (open) for (const id of ids) rows.push({ type: 'row', id });
    }
    for (const id of loose) rows.push({ type: 'row', id });
  }

  // ---------- moving around ----------
  select(id: string | null, view: View = 'item') {
    if (this.held && this.held !== id) this.release();
    this.settingsTab = null;
    this.movedOn = null;
    this.reviewAsk = null;
    // Round 25: another thread opens where New thread was; what was typed in it stays as a draft.
    this.newOpen = false;
    this.sel = id;
    this.view = view;
    void this.showSelected();
  }
  /** The selection moved on by the app itself (see movedOn). */
  moveOn(id: string | null) {
    this.select(id);
    this.movedOn = id;
  }
  release() {
    const id = this.held;
    this.held = null;
    if (!id) return;
    const s = this.shells.get(id);
    if (s) {
      this.place(s, false);
      this.publish();
    }
    this.answers.delete(id);
  }
  move(d: number) {
    const o = this.listOrder();
    if (!o.length) return;
    let k = this.sel ? o.indexOf(this.sel) : -1;
    k = k < 0 ? 0 : Math.max(0, Math.min(o.length - 1, k + d));
    this.select(o[k]);
  }
  setTab(t: Tab) {
    this.release();
    // Round 26 (Sam's 47): another tab or place leaves New thread for its own view (her words stay a draft).
    this.newOpen = false;
    clearPicks();
    // Round 26 (Sam's 31): the Inbox has no tabs; a tab's key (Go to Changed, Go to Done) shows its group's first row.
    if (this.nav === 'inbox') {
      if (t === 'done') this.flipped.add(DONE_FOLD);
      const id = this.phone ? undefined : this.listOrder().find((x) => groupOf(this.shells.get(x)) === t);
      if (id) this.moveOn(id);
      return;
    }
    this.tab = t;
    if (this.phone) return;
    const o = this.listOrder();
    if (!this.sel || !o.includes(this.sel)) this.moveOn(o[0] ?? null);
    else this.view = 'item';
  }
  inboxScope = $state<'Inbox' | 'All' | 'Archived' | 'Snoozed'>('Inbox');
  readonly inboxSubset = $derived.by(() => {
    const scope = this.inboxScope;
    if (this.nav !== 'inbox' || scope === 'Inbox' || scope === 'All') return null;
    const now = this.minute;
    return this.all.filter(id => {
      const s = this.shells.get(id);
      return s && this.passes(id) && (scope === 'Archived' ? s.archived : !s.archived && (s.snoozedUntil ?? 0) > now);
    });
  });
  setInboxScope(scope: App['inboxScope']) {
    this.inboxScope = scope;
    this.threadState = null;
    this.setFilter(this.filter, 'inbox');
  }
  setNav(n: Nav) {
    this.inboxScope = n === 'threads' ? 'All' : 'Inbox';
    if (n === 'threads') n = 'inbox';
    this.threadState = null;
    this.release();
    // Round 26 (Sam's 47): another tab or place leaves New thread for its own view (her words stay a draft).
    this.newOpen = false;
    // GITHUB.md: a place of the sidebar, the rail or the tab bar leaves the Repository place. Round 12: and Bots, so
    // Spending or Schedules asked for from the command menu or a link while Bots shows is what shows.
    if (this.view === 'git' || this.view === 'bots') this.view = 'item';
    clearPicks();
    this.nav = n;
    this.filter = null;
    if (n === 'inbox') this.tab = 'need';
    this.sideOverlay = false;
    if (n === 'review') {
      this.pstack = [];
      this.select(null);
      return;
    }
    if (this.phone || n === 'machines' || n === 'schedules' || n === 'spend') return;
    const o = this.listOrder();
    if (!this.sel || !o.includes(this.sel)) this.moveOn(o[0] ?? null);
    else this.view = 'item';
    this.sideOverlay = false;
  }
  setFilter(f: Filter, nav: Nav = 'inbox') {
    if (nav === 'threads') { nav = 'inbox'; this.inboxScope = 'All'; }
    this.release();
    // Round 26 (Sam's 47): another tab or place leaves New thread for its own view (her words stay a draft).
    this.newOpen = false;
    if (this.view === 'git') this.view = 'item';
    clearPicks();
    this.nav = nav;
    this.filter = f;
    this.sideOverlay = false;
    if (!this.phone) this.moveOn(this.listOrder()[0] ?? null);
  }
  openThread(id = this.sel) {
    if (!id) return;
    if (this.sel !== id) this.select(id, 'thread');
    else this.view = 'thread';
  }
  back() {
    // A finger's menu on a touch screen first (round 7: Back went past it).
    if (ctx.sheet && ctxSheet.close) return void ctxSheet.close();
    // Round 13: then the last sheet raised (phone/back-stack).
    if (backToHeld()) return;
    if (this.menu) return void (this.menu = false);
    if (this.sheet) return void this.closeSheet();
    // Round 25: New thread is a page; Back leaves it (what was typed stays as a draft).
    if (this.newOpen) return void (this.newOpen = false);
    // Round 16 (ghlinks): a GitHub link's page, over everything on a phone and the Fold's right page.
    if (closeGhPage()) return;
    if (closeAddonPage()) return;
    if (closeTerminalPage()) return;
    if (closePreviewPage()) return;
    if (closeFilesPage()) return;
    if (closeSidePage(this.layout !== 'computer')) return;
    if (this.sideOverlay) return void (this.sideOverlay = false);
    if (this.settingsTab) return void (this.settingsTab = null);
    if (this.view === 'bots') return void (this.botsBack?.() || (this.view = 'item'));
    if (this.view === 'git') return void (this.gitBack?.() || (this.view = 'item'));
    if (this.phone) return void this.popPage();
    if (this.view === 'thread' || this.view === 'new' || this.view === 'devices') this.view = 'item';
  }

  // ---------- the phone's pages and the sheets (phone and Fold) ----------
  /** Moves between the three layouts, keeping what is open. */
  setLayout(l: Layout) {
    if (l === this.layout) return;
    const was = this.layout;
    this.detail?.captureLayoutPlace?.();
    carryFiles(this, was, l);
    this.layout = l;
    // Round 25: New thread open stays open, as a computer's pane or a phone's or Fold's page; what was typed stays.
    const nt = this.newOpen && !!this.newThread;
    this.sheet = null;
    if (l === 'phone') {
      // From a Fold or a computer: what the right page showed becomes the open page.
      this.pstack = this.sel && this.view !== 'new' && this.view !== 'devices' ? [{ id: this.sel, view: this.view === 'thread' ? 'thread' : 'item', ...(this.view !== 'thread' && this.reviewAsk?.id === this.sel ? { review: true } : {}) }] : [];
      if (!this.pstack.length) this.select(null);
    } else if (was === 'phone') {
      this.pstack = [];
      if (this.nav === 'machines' && l === 'computer') this.nav = 'inbox';
      if (!this.sel) this.moveOn(this.listOrder()[0] ?? null);
    }
    this.newOpen = nt;
  }
  /** A row tapped: on a phone its page is pushed; on a Fold and a computer it is selected in place. */
  openRow(id: string) {
    if (!this.phone) return this.select(id);
    this.pushPage(id, 'item');
  }
  pushPage(id: string, view: Page['view']) {
    if (this.held && this.held !== id) this.release();
    this.newOpen = false;
    this.pstack = [...this.pstack, { id, view }];
    this.sel = id;
    this.view = view;
    this.reviewAsk = null;
    void this.showSelected();
  }
  /** One page back. The last one goes back to the list, and the thread is closed on the engine. */
  popPage() {
    if (!this.pstack.length) return;
    this.pstack = this.pstack.slice(0, -1);
    const top = this.pstack.at(-1);
    if (top) {
      this.sel = top.id;
      this.view = top.view;
      return;
    }
    this.release();
    this.sel = null;
    this.view = 'item';
    void this.showSelected();
  }
  /** The thread's conversation from its item: a page of its own on a phone, the right page on a Fold. */
  toThread(id = this.sel) {
    if (!id) return;
    if (this.phone) this.pushPage(id, 'thread');
    else this.openThread(id);
  }
  /** Back to a thread's item (its decision or review) from its conversation. Round 20: a ready thread's review is
   *  asked for, so it opens on its changes even where the device opens such a thread to its conversation. */
  toItem(id = this.sel) {
    if (!id) return;
    const ask = { id, n: (this.reviewAsk?.n ?? 0) + 1 };
    if (!this.phone) {
      if (this.sel !== id) this.select(id);
      this.reviewAsk = ask;
      this.view = 'item';
      return;
    }
    this.reviewAsk = ask;
    const st = this.pstack;
    const prev = st.at(-2);
    // The page under this one is the review only where it shows the review (not a ready thread opened to its thread).
    if (prev && prev.id === id && prev.view === 'item' && (prev.review || this.readyOpens(id, false) !== 'thread')) return this.popPage();
    this.pstack = [...st.slice(0, -1), { id, view: 'item', ...(this.readyOpens(id, false) ? { review: true } : {}) }];
    this.view = 'item';
  }
  /** Round 20 (readyview): what Commits and Checks need in a thread's review: a branch of its own or a git project,
   *  and a pull request. ReviewPane's tabs are drawn from the same. */
  reviewTabsOf(id: string) {
    const s = this.shells.get(id);
    const project = this.project(s?.projectId);
    return { commits: (this.has('worktrees') && !!s?.worktree) || (this.has('git') && !!project?.isGit), checks: this.has('pull-requests') && !!s?.pr };
  }
  /** Round 20 (readyview): what a thread's item shows when it is ready to review (null when it is not): its thread,
   *  or its review on Changes, Commits or Checks, as this device chose (Settings → General → Ready to review). `asked`:
   *  the review was asked for by its key; by default, as the computer's or the Fold's last "Review the changes" says. */
  readyOpens(id: string, asked = this.reviewAsk?.id === id): ReadyOpens | null {
    const s = this.shells.get(id);
    if (!s || s.done || this.decisionKind(id) !== 'review') return null;
    return readyOpens(readyPref.v, { tabs: this.layout === 'computer', ...this.reviewTabsOf(id) }, asked);
  }
  openSheet(s: Sheet) {
    this.sheet = s;
  }
  closeSheet() {
    this.sheet = null;
    this.commentAt = null;
  }
  /** How many steps Back can take now (pages, a sheet, the command menu), for the system's Back on Android. */
  get depth() {
    let d = this.pstack.length + (this.sheet ? 1 : 0) + (ctx.sheet ? 1 : 0) + backHeld.n + (this.menu ? 1 : 0) + (this.settingsTab && this.layout !== 'computer' ? 1 : 0) + (term.page ? 1 : 0) + (pvPage.id ? 1 : 0) + ghDepth() + addonDepth() + filesDepth() + sideDepth(this.layout !== 'computer');
    if (this.layout === 'fold' && this.view === 'thread') d += 1;
    if (this.newOpen && this.layout !== 'computer') d += 1;
    if (this.view === 'bots' && this.layout !== 'computer') d += 1 + this.botsDepth;
    if (this.view === 'git' && this.layout !== 'computer') d += 1 + this.gitDepth;
    return d;
  }

  /** Opens the selected thread's detail on the engine and closes the one before. `again`: open it again even when it
   *  is showing (after a reconnect the engine no longer sends its events), keeping the view. */
  /** @internal for the phone's and Devices' own modules. */
  async showSelected(again = false, limit = 0) {
    const id = this.sel;
    const machine = id ? this.machine(this.shells.get(id)?.machineId) : undefined;
    // Linked computers may only accept 4 MiB per frame. Keep their older pages small as well.
    const paging = this.has('paging');
    const linked = paging && machine?.self === false;
    const pageSize = linked ? THREAD_TAIL : LOCAL_PAGE;
    if (again && id && this.detail?.id === id) {
      const ticket = ++this.openTicket;
      const v = this.detail;
      v.error = false;
      v.pageSize = pageSize;
      try {
        // Install the latest snapshot before awaiting history. New events must
        // always land in the view we keep, even if the very next page fails.
        const want = paging ? Math.min(limit, 2000) : 0;
        const draftVersion = v.composer.version;
        const d = await this.engine.threadOpen({ id, ...(paging ? { limit: THREAD_TAIL, compact: true } : {}) });
        const current = () => ticket === this.openTicket && this.detail === v && !this.disposed;
        if (!current()) return;
        if (paging && v.loaded && (!want || (d.more && want > d.entries.length))) v.refresh(d, draftVersion);
        else v.load(d, draftVersion);
        v.opened = true;
        this.retryDelay = 0;
        v.refreshed++;
        if (this.missing && d.entries.some(e => e.id === this.missing?.entry)) this.missing = undefined;
        this.putShell(d.shell, true);
        this.publish();
        if (want) await v.rebuildEarlier(d, want, current);
      } catch (e) {
        if (ticket !== this.openTicket || this.detail !== v) return;
        if (!v.loaded) v.error = true;
        if (!this.retryDelay && !isFarRefusal(e)) this.fail(e);
        this.retryOpen(v, e);
      }
      return;
    }
    if (this.detail?.id === id) return;
    const ticket = ++this.openTicket;
    this.missing = undefined;
    this.retryDelay = 0;
    this.cancelRecovery();
    const prev = this.detail;
    if (prev) {
      prev.closed = true;
      this.away?.keepView(prev);
      if (prev.opened) void this.engine.threadClose({ id: prev.id }).catch(() => {});
      this.kept.put(prev);
    }
    if (this.review && this.review.threadId !== id) this.review = null;
    // A thread just made is selected on thread.create's reply, which comes before its shell event: it is opened all
    // the same, and thread.open brings the shell.
    if (!id) {
      this.detail = null;
      return;
    }
    // Round 29 (141): a thread she left a moment ago is drawn as she left it, then caught up.
    const was = this.shells.has(id) ? this.kept.take(id) : undefined;
    if (was) was.closed = was.opened = false;
    const v = was ?? new ThreadView(this, id);
    v.pageSize = pageSize;
    this.detail = v;
    // The engine is asked once the task's other presses are done: J and K pressed many times in one task (a key held
    // while the page is busy) open the thread they end on, not each one passed (round 7; each open and close was a
    // copy of the thread for nothing).
    await Promise.resolve();
    if (ticket !== this.openTicket || this.detail !== v) return;
    // REMOTE.md (round 9): while the computer is away, the thread as the copy kept it.
    if (this.away?.offline && (was || this.away.open(v, false))) return;
    v.opened = true;
    try {
      const draftVersion = v.composer.version;
      const d = await this.engine.threadOpen({ id, ...(paging ? { limit: THREAD_TAIL, compact: true } : {}) });
      // Leaving already sent thread.close. A late second close can remove
      // the new subscription if the same thread has since been reopened.
      if (ticket !== this.openTicket || this.detail !== v) return;
      if (was) v.refresh(d, draftVersion);
      else v.load(d, draftVersion);
      this.putShell(d.shell, true);
      this.publish();
    } catch (e) {
      if (ticket !== this.openTicket || this.detail !== v) return;
      // A thread that is gone (deleted elsewhere) shows nothing rather than an error.
      if (e instanceof EngineError && e.code === 'not-found' && !this.shells.has(id)) this.detail = null;
      // Round 29: what was kept of it stays drawn.
      else if (was || this.away?.open(v, true)) {
        v.opened = false;
        this.retryOpen(v, e);
      }
      else {
        v.error = true;
        // Round 28 (Sam's 120): a thread on a computer that can't be reached says Offline in its own head
        // (offline/reach.ts); no toast of the engine's reasons on top.
        if (!isFarRefusal(e)) this.fail(e);
      }
    }
  }

  // ---------- toasts ----------
  say(text: string, undo?: () => void, note = false) {
    clearTimeout(this.toastTimer);
    const n = (this.toast?.n ?? 0) + 1;
    this.toast = { n, text, ...(undo ? { undo } : {}), ...(note ? { note } : {}) };
    this.toastTimer = setTimeout(() => {
      if (this.toast?.n === n) this.toast = null;
    }, undo ? 5000 : 2600);
  }
  /** A toast that reports a problem or gives a hint: no tick (polish 28). */
  warn(text: string) {
    this.say(text, undefined, true);
  }
  fail(e: unknown) {
    if (this.away?.fail(e)) return;
    const code = e instanceof EngineError ? e.code : 'internal';
    // SET.md: another computer of the set that can't be reached is said in the engine's own words.
    const far = code === 'unavailable' && e instanceof Error && /can.t be reached|did not answer|link .*dropped/i.test(e.message);
    // PROTOCOL-2.md "Spend and budgets": a turn refused at a spent budget says which budget and how to raise it.
    const budget = code === 'conflict' && e instanceof Error && /^Not started: /.test(e.message);
    this.warn(far || budget ? (e as Error).message : code === 'conflict' ? W.conflict : code === 'unavailable' ? W.unavailable : W.failedAction);
    if (!(e instanceof EngineError)) console.error(e);
  }
  private async run(p: Promise<unknown>) {
    try {
      await p;
      return true;
    } catch (e) {
      this.fail(e);
      return false;
    }
  }

  /** What the detail shows for the selection: a decision kind, kept after it was answered. */
  decisionKind(id = this.sel): P.AttentionKind | undefined {
    if (!id) return undefined;
    const a = this.answers.get(id);
    if (a) return a.kind;
    return this.shells.get(id)?.attention.kind;
  }
  /** 1, 2, 3: the scope of a request or the answer to a question. */
  pick(n: number) {
    const id = this.sel;
    const pd = this.pendingOf();
    if (!id || !pd || this.answers.has(id)) return;
    // Round 14 (lane r14-thread, 25): the number answers at once, as a press of its key does; on a card of several, it
    // answers the question in view and goes on to the next.
    if (pd.type === 'question' && (pd.multi || pd.more?.length)) void import('../screens/cards/qstate.svelte').then((m) => m.pickKey(pd, n, this, id));
    else if (pd.type === 'question') {
      const c = pd.choices[n];
      if (c) void this.answer(c.id);
    } else if (pd.type === 'request') {
      const order: P.Scope[] = ['once', 'thread', 'project'];
      const sc = order[n];
      if (sc && pd.scopes.includes(sc)) {
        // Round 10 (join): the reach belongs to this request, so the chat's Allow key, mounting after a key picked it
        // (the thread's pane comes after the first screen), keeps it (screens/thread/req.ts freshReach).
        this.reachFor.set(id, pd.id);
        this.scope.set(id, sc);
      }
    }
  }
  input(key = false) {
    this.lastInput = performance.now();
    if (key) this.lastKey = this.lastInput;
    this.tickClock();
  }

  // ---------- doing ----------
  private shellSel() {
    return this.sel ? this.shells.get(this.sel) : undefined;
  }
  pendingOf(id: string | null = this.sel): P.Pending | undefined {
    if (!id || this.detail?.id !== id) return undefined;
    return this.detail.pending[0];
  }
  /** The next request or question after this one, for "Next: Muse's question". */
  nextNeed(after: string) {
    return this.need.find((id) => id !== after && bucketOf(this.shells.get(id)!) === 'need');
  }

  async allow(scope?: P.Scope) {
    const s = this.shellSel();
    const pd = this.pendingOf();
    if (!s || !pd || pd.type !== 'request') return;
    // Round 9, lane cards: A on a plan is Approve and build.
    if (pd.tool === 'plan') return void (await (await import('../screens/cards/qstate.svelte')).approvePlan(this, s.id, pd));
    const sc = scope ?? this.scope.get(s.id) ?? 'once';
    this.held = s.id;
    const proj = this.project(s.projectId)?.name;
    const r = await this.answerOut(s, pd, { id: pd.id, decision: 'allow', scope: sc });
    if (r === 'waits') this.answers.set(s.id, { kind: 'request', pending: pd, text: this.away!.answerWaits(s, true), next: true, waits: true, scope: sc });
    else if (r === 'ok') {
      this.answers.set(s.id, { kind: 'request', pending: pd, text: `${W.allowed(sc, proj)} ${W.carriesOn(this.agentName(s.agentId))}`, next: true, scope: sc });
      this.toldAnswer(s.id, W.allowed(sc, proj));
    } else this.held = null;
  }
  async deny() {
    const s = this.shellSel();
    const pd = this.pendingOf();
    if (!s || !pd || pd.type !== 'request') return;
    // Round 9, lane cards: with words typed beside it, Deny says what to do instead.
    const note = this.notes.get(s.id)?.trim();
    if (note || pd.tool === 'plan') return void (await (await import('./cards-req.svelte')).denyWith(this, s.id, pd, note ?? ''));
    this.held = s.id;
    const r = await this.answerOut(s, pd, { id: pd.id, decision: 'deny' });
    if (r === 'waits') this.answers.set(s.id, { kind: 'request', pending: pd, text: this.away!.answerWaits(s, false), next: true, waits: true, quiet: true });
    else if (r === 'ok') {
      this.answers.set(s.id, { kind: 'request', pending: pd, text: `${W.denied} ${W.toldNo(this.agentName(s.agentId))}`, next: true });
      this.toldAnswer(s.id, W.denied);
    } else this.held = null;
  }
  async answer(choiceId = this.sel ? this.choice.get(this.sel) : undefined, text?: string) {
    const s = this.shellSel();
    const pd = this.pendingOf();
    if (!s || !pd || pd.type !== 'question') return false;
    if (text?.trim()) choiceId = undefined;
    // Round 9, lane cards: a card of several questions, or of any that apply, is answered as a whole; words typed in
    // the composer answer the question in view.
    if (pd.multi || pd.more?.length) {
      const m = await import('../screens/cards/qstate.svelte');
      if (this.pendingOf(s.id)?.id !== pd.id || this.answers.has(s.id)) return false;
      if (text?.trim()) {
        if (!m.composerQuestion(pd, false)) return false;
        m.setWords(pd, m.cardOf(pd).page, text);
      }
      return m.advance(this, s.id, pd);
    }
    if (!choiceId && !text?.trim()) {
      this.warn(W.pickFirst);
      return false;
    }
    this.held = s.id;
    const params = choiceId ? { id: pd.id, choiceId } : { id: pd.id, text: text!.trim() };
    const r = await this.answerOut(s, pd, params);
    if (r === 'waits') {
      this.answers.set(s.id, { kind: 'question', pending: pd, text: this.away!.answerWaits(s, false), next: true, waits: true });
      return true;
    }
    if (r === 'gone') {
      // r16-answer: the question had gone as she answered it: her answer goes to the agent as her message.
      const words = choiceId ? (pd.choices.find((c) => c.id === choiceId)?.title ?? '') : text!.trim();
      const said = await (await import('./answer-gone')).asMessage(this, s.id, words);
      if (said) this.answers.set(s.id, { kind: 'question', pending: pd, text: said, next: true });
      else this.held = null;
      return !!said;
    }
    if (r === 'ok') {
      const title = choiceId ? (pd.choices.find((c) => c.id === choiceId)?.title ?? '') : text!.trim();
      this.answers.set(s.id, { kind: 'question', pending: pd, text: `${W.answered(title)} ${W.carriesOn(this.agentName(s.agentId))}`, next: true });
      this.toldAnswer(s.id, W.answerSent(this.agentName(s.agentId)));
      return true;
    }
    this.held = null;
    return false;
  }
  /** Not loaded yet (a computer's first seconds): a thread on a computer that is away waits for the outbox; any other
   *  goes straight, as before round 9, and the outbox loads for the next. */
  private async awayFor(machineId: string | undefined) {
    if (this.away || this.demo) return;
    const m = this.machine(machineId);
    if (m && !m.self && !m.online) await this.loadAway();
    else void this.loadAway();
  }
  /** An answer through the outbox (REMOTE.md, round 9), or straight while it is not loaded. 'failed' was said. */
  private async answerOut(s: P.ThreadShell, pd: P.Pending, params: P.AnswerRequestParams | P.AnswerQuestionParams): Promise<'ok' | 'waits' | 'failed' | 'gone'> {
    try {
      await this.awayFor(s.machineId);
      if (!this.away) return (await this.engine.pendingAnswer(params), 'ok');
      const r = await this.away.answer(s, pd, params);
      return r === 'no' ? 'failed' : r;
    } catch (e) {
      // r16-answer: a question that had gone as she answered it (the caller sends her answer as a message).
      if (pd.type === 'question' && e instanceof EngineError && e.code === 'conflict') return 'gone';
      this.fail(e);
      return 'failed';
    }
  }
  /** A call that can wait (REMOTE.md, round 9): through the outbox once it is loaded, else straight. A string
   *  answer means it waits. */
  async out<M extends P.Method>(method: M, params: P.Params<M>, threadId: string, text?: string): Promise<P.Reply<M> | 'waits'> {
    const send = method === 'thread.steer' || (method === 'thread.send' && !('at' in params));
    const report = send ? this.analytics?.action(this.shells.get(threadId)) : undefined;
    try {
      await this.awayFor(this.shells.get(threadId)?.machineId);
      if (method === 'thread.send' && !('at' in params) && !this.guest) {
        params = { ...params, ...predictionRequest() };
      }
      const view = send && this.detail?.id === threadId ? this.detail : null;
      const before = view?.sentEvents;
      const result = await (this.away ? this.away.out(method, params as Record<string, unknown>, threadId, text) : this.engine.call(method, params));
      report?.(result === 'waits' ? 'waiting' : 'sent');
      if (send && result !== 'waits') {
        cue('send');
        if (view && this.detail === view && view.sentEvents === before) {
          this.checkTail(view, 'send', 900, () => view.sentEvents === before);
        }
      }
      return result as P.Reply<M> | 'waits';
    } catch (e) {
      report?.('sendError');
      throw e;
    }
  }
  async retry(id = this.sel) {
    const s = id ? this.shells.get(id) : undefined;
    if (!s || (s.run !== 'failed' && s.attention.kind !== 'failure')) return;
    if (await this.run(this.engine.threadRetry({ id: s.id }))) {
      this.held = s.id;
      this.answers.set(s.id, { kind: 'failure', text: `${W.retrying} ${W.carriesOn(this.agentName(s.agentId))}` });
      this.toldAnswer(s.id, W.retrying);
    }
  }
  async markDone(id = this.sel) {
    const s = id ? this.shells.get(id) : undefined;
    if (!s || s.done) return;
    const order = this.listOrder();
    const k = order.indexOf(s.id);
    if (!(await this.run(this.engine.threadUpdate({ id: s.id, done: true })))) return;
    if (this.phone) {
      if (this.pstack.some((x) => x.id === s.id)) while (this.pstack.length) this.popPage();
    } else if (this.sel === s.id) {
      const rest = this.listOrder().filter((x) => x !== s.id);
      this.moveOn(rest[Math.min(Math.max(k, 0), rest.length - 1)] ?? null);
    }
    this.say(W.markedDone, () => {
      void this.engine.threadUpdate({ id: s.id, done: false }).then(() => (this.phone ? undefined : this.select(s.id)), (e) => this.fail(e));
      this.toast = null;
    });
  }
  async snooze(id = this.sel) {
    const s = id ? this.shells.get(id) : undefined;
    if (!s) return;
    const { at, words } = snoozeTime(Date.now());
    const order = this.listOrder();
    const k = order.indexOf(s.id);
    if (!(await this.run(this.engine.threadUpdate({ id: s.id, snoozedUntil: at })))) return;
    if (this.phone) {
      if (this.pstack.some((x) => x.id === s.id)) while (this.pstack.length) this.popPage();
    } else if (this.sel === s.id) {
      const rest = this.listOrder().filter((x) => x !== s.id);
      this.moveOn(rest[Math.min(Math.max(k, 0), rest.length - 1)] ?? null);
    }
    this.say(W.snoozedUntil(words), () => {
      void this.engine.threadUpdate({ id: s.id, snoozedUntil: 0 }).then(() => (this.phone ? undefined : this.select(s.id)), (e) => this.fail(e));
      this.toast = null;
    });
  }
  async wake(id = this.sel) {
    if (id && (await this.run(this.engine.threadUpdate({ id, snoozedUntil: 0 })))) this.say(W.woke);
  }
  async markUnread(id = this.sel) {
    if (id && (await this.run(this.engine.threadUpdate({ id, unread: true })))) this.say(W.markedUnread);
  }
  async rename(id: string, title: string) {
    await this.run(this.engine.threadUpdate({ id, title }));
  }
  async remove(id: string) {
    if (await this.run(this.engine.threadDelete({ id }))) this.say(W.deleted);
  }
  async setAccess(id: string, access: P.Access) {
    if (await this.run(this.engine.threadUpdate({ id, access }))) this.say(W.movedTo(accessName(access)));
  }
  /** With `effort`, the thread's effort changes with it in the same update ('' clears it; round 15, effort-key.ts). */
  async setModel(id: string, model: string, effort?: string) {
    await this.run(this.engine.threadUpdate({ id, model, ...(effort !== undefined ? { effort } : {}) }));
  }
  async setFast(id: string, fast: boolean, pick?: { agentId: string; model?: string; effort?: string }) {
    const before = this.shells.get(id);
    const change = pick && (before?.agentId !== pick.agentId || before.model !== pick.model || before.effort !== pick.effort)
      ? { agentId: pick.agentId, model: pick.model ?? '', effort: pick.effort ?? '' } : {};
    return this.run(this.engine.threadUpdate({ id, ...change, fast }));
  }
  async setEffort(id: string, effort: string) {
    await this.run(this.engine.threadUpdate({ id, effort }));
  }
  async setAgent(id: string, agentId: string) {
    return this.run(this.engine.threadUpdate({ id, agentId }));
  }
  async send(id: string, text: string, mentions?: P.Mention[]) {
    const s = this.shells.get(id);
    const t = text.trim();
    if (!s || !t) return false;
    // r17-terms: a guest's words are a comment, never a message to the owner's agent.
    if (this.guest) {
      this.say(guestWords(this.guest.owner));
      return false;
    }
    const pd = this.pendingOf(id);
    // With a question waiting, what is typed answers it.
    if (pd?.type === 'question' && pd.allowText) return this.answer(undefined, t);
    // Round 26 (lane composer, Sam's 54): the same words to the same thread, pressed again while they are on their way
    // (a key pressed fast, as Resume under a restarted engine), go once.
    const k = `${id}\n${t}`;
    if (this.sendingNow.has(k)) return true;
    this.sendingNow.add(k);
    try {
      const r = await this.out('thread.send', { id, text: t, ...(mentions?.length ? { mentions } : {}) }, id, t);
      if (this.chat !== id && !waits(r) && (r as P.Reply<'thread.send'>).queued) this.say(W.queuedToast(this.agentName(s.agentId)));
      return true;
    } catch (e) {
      this.fail(e);
      return false;
    } finally {
      this.sendingNow.delete(k);
    }
  }
  async stop(id = this.sel) {
    const s = id ? this.shells.get(id) : undefined;
    if (!s || (s.run !== 'working' && s.run !== 'waiting')) return;
    if (await this.run(this.engine.threadStop({ id: s.id }))) this.say(W.stoppedAgent(this.agentName(s.agentId)));
  }
  async unqueue(id: string, queuedId: string) {
    await this.run(this.out('thread.unqueue', { id, queuedId }, id));
  }

  // new thread
  /** The model and effort a new thread with this agent starts on: Settings', else the agent's own. */
  startsWith(agentId: string, source?: P.Agent): { model?: string; effort?: string } {
    const a = source ?? this.agent(agentId);
    const wanted = this.settings?.defaultModels[agentId];
    const model = wanted && (!source?.models.length || source.models.some(m => m.id === wanted)) ? wanted : a?.defaultModel;
    const effort = this.settings?.defaultEfforts[agentId];
    return { ...(model ? { model } : {}), ...(effort ? { effort } : {}) };
  }
  /** New thread's project changed: where it runs follows Settings for that project. */
  pickProject(projectId: string | undefined) {
    const n = this.newThread;
    if (!n) return;
    const worktree = !!this.settings?.defaultWorktree && this.has('worktrees') && !!this.project(projectId)?.isGit;
    this.newThread = { ...n, projectId, worktree };
  }
  // Independent of Inbox sort, temporary filters and individual draft choices.
  defaultProjectId = $state((() => {
    try { return localStorage.getItem('lumen.defaultProject') ?? ''; }
    catch { return ''; }
  })());
  setDefaultProject(id: string) {
    this.defaultProjectId = id;
    try {
      if (id) localStorage.setItem('lumen.defaultProject', id);
      else localStorage.removeItem('lumen.defaultProject');
    } catch { this.say('Default project saved for this session only.'); }
  }
  startNew() {
    // r17-terms: a guest starts no thread (an agent's plan is its owner's).
    if (this.guest) return void this.say(guestWords(this.guest.owner));
    this.settingsTab = null;
    this.menu = false;
    this.sideOverlay = false;
    // Round 27 (Sam's 66): a computer's Schedules, Spending and Repository draw their own page where a thread shows, so
    // New thread opened unseen there; it opens over the Inbox. A computer chosen in the filter starts it there.
    const fm = this.filter && 'machineId' in this.filter ? this.filter.machineId : undefined;
    if (this.layout === 'computer' && (this.view === 'git' || this.nav === 'schedules' || this.nav === 'spend')) this.setNav('inbox');
    // Round 25: each New thread starts afresh; one with words in it is kept as its draft, a row in the lists.
    const ready = (a?: P.Agent) => !!a && a.installed && !a.problem;
    const pref = this.agent(this.settings?.defaultAgent);
    const first = ready(pref) ? pref : this.agents.find(ready);
    const pinned = this.project(this.defaultProjectId);
    const proj = pinned?.id ?? chosenProjects(this.filter)[0]
      ?? (fm ? this.projects.find((p) => p.machineId === fm)?.id : this.projects[0]?.id);
    const worktree = !!this.settings?.defaultWorktree && this.has('worktrees') && !!this.project(proj)?.isGit;
    this.openNew({ ...(proj ? { projectId: proj } : fm ? { machineId: fm } : {}), agentId: first?.id ?? '', ...(first ? this.startsWith(first.id) : {}), access: this.settings?.defaultAccess ?? 'acceptEdits', text: '', ...(worktree ? { worktree } : {}) });
  }
  /** Round 25: New thread with these choices (and words), shown where threads show. The one open before keeps its
   *  words as a draft; an empty one leaves nothing. */
  openNew(n: NewThread) {
    syncDraft(this);
    this.newKey = draftKey();
    this.newThread = n;
    syncDraft(this);
    this.showNew();
  }
  /** A draft's row chosen: New thread again, as it was left. */
  openDraft(key: string) {
    const d = findDraft(key);
    if (!d) return;
    this.settingsTab = null;
    this.menu = false;
    this.sideOverlay = false;
    if (this.newKey !== key) {
      syncDraft(this);
      this.newKey = key;
      this.newThread = JSON.parse(JSON.stringify(d.n));
      // Older failed starts saved a second, stale list of ids. The composer restores files from d.atts.
      if (this.newThread) delete this.newThread.attachments;
    }
    this.showNew();
  }
  /** New thread shows where threads show: a computer's thread pane, a phone's page, the Fold's right page. */
  showNew() {
    if (this.held) this.release();
    this.sheet = null;
    this.newOpen = true;
  }
  async create(mentions?: P.Mention[], attachments = this.newThread?.attachments) {
    const n = this.newThread;
    if (!n) return;
    if (!n.text.trim()) return void this.warn(W.needsText);
    // Round 26 (lane composer, Sam's 54: many presses of Start made many threads): one start at a time.
    if (this.creating) return;
    this.creating = true;
    const key = this.newKey;
    try {
      // r17-terms: before an agent's first run on this computer, its company's data notice (once).
      if (!(await import('../terms/data-notice').then((m) => m.dataNotice(this, n.agentId, n.machineId ?? this.project(n.projectId)?.machineId)))) return;
      if (key) {
        syncDraft(this);
        sendingDraft(this, key);
      }
      const report = this.analytics?.action(n);
      const fast = n.fastChoice && (await import('../screens/compose/fast')).fastForSend(this, n);
      const r = await this.engine.threadCreate({ ...(!this.guest && predictionRequest()), ...(n.projectId ? { projectId: n.projectId } : {}), agentId: n.agentId, ...(fast ? { fast: true, model: fast } : n.model ? { model: n.model } : {}), ...(n.effort ? { effort: n.effort } : {}), access: n.access, text: n.text.trim(), ...(n.worktree && this.project(n.projectId)?.isGit ? { worktree: true } : {}), ...(attachments?.length ? { attachments } : {}), ...(n.machineId && !n.projectId ? { machineId: n.machineId } : {}), ...(mentions?.length ? { mentions } : {}) });
      report?.('thread');
      // Round 25: the draft's row gives way to the thread's row as soon as that is in the lists (drafts.svelte.ts).
      cue('send');
      if (key) sentDraft(this, key, r.threadId);
      if (this.newKey === key) {
        this.newThread = null;
        this.newKey = null;
      }
      this.newOpen = false;
      this.nav = 'inbox';
      this.tab = 'need';
      this.filter = null;
      this.sheet = null;
      if (this.phone) {
        this.pstack = [];
        this.pushPage(r.threadId, 'thread');
      } else this.select(r.threadId, 'thread');
      this.say(W.started);
    } catch (e) {
      if (key) unsentDraft(key);
      if (attachments?.length && e instanceof EngineError && e.code === 'not-found' && /no attachment/i.test(e.message)) {
        this.warn(W.missingAttachment);
      } else this.fail(e);
    } finally {
      this.creating = false;
    }
  }

  /** The first open: no project or no thread yet. What to do first shows until there are both. */
  get firstRun() {
    // Only once the snapshot is in: between hello and sync the lists are empty on every engine.
    return this.status === 'open' && !!this.info && (!this.projects.length || !this.all.length);
  }
  // projects
  /** The project added, or null when it wasn't (round 22: New thread chooses the one added). */
  async addProject(path: string): Promise<P.Project | null> {
    try {
      const r = await this.engine.projectAdd({ path });
      this.say(W.projectAdded(r.project.name));
      return r.project;
    } catch (e) {
      if (e instanceof EngineError && e.code === 'conflict') this.warn(W.projectExists);
      else this.fail(e);
      return null;
    }
  }
  async renameProject(id: string, name: string) {
    await this.run(this.engine.projectUpdate({ id, name }));
  }
  async removeProject(id: string) {
    const p = this.project(id);
    if (p && (await this.run(this.engine.projectRemove({ id })))) this.say(W.projectRemoved(p.name));
  }

  // other devices (REMOTE.md), on a computer
  private async loadRemote() {
    try {
      this.remote = await this.engine.remoteGet();
    } catch {
      this.remote = null;
    }
  }
  /** Devices is a part of Settings (POLISH.md 67): the sidebar's phone key and the command menu open it there. */
  showDevices() {
    this.openSettings('devices');
    if (!this.remote) void this.loadRemote();
  }
  /** Settings, on the part asked for: the detail column on a computer, a page of its own on a phone and a Fold. */
  openSettings(tab: SettingsTab = 'general') {
    this.release();
    this.menu = false;
    this.sideOverlay = false;
    this.sheet = null;
    this.settingsTab = tab;
  }
  copy(text: string) {
    // The clipboard may be closed to the page; the toast still says what was meant.
    try {
      navigator.clipboard?.writeText(text).catch(() => {});
    } catch {
      /* no clipboard */
    }
    this.say(W.copied);
  }
}

export { colourOf, markOf };
