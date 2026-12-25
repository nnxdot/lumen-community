// REMOTE.md "When the computer is away" (round 9): the app's side of the offline copy and the outbox. Loaded on
// demand when the App connects (not in a computer's first script), it:
// - shows the copy at launch on a phone, before any connection, until the computer answers and the app has synced;
// - writes the copy 2 s after the first change since the last write, at most every 10 s, and at once when the page
//   goes to the background (one timer, set only by a change: nothing runs while nothing changes);
// - opens a thread from the copy while the computer is away;
// - puts every message, queue change and answer through the outbox, and says in words what waits;
// - refuses an Allow while the computer is away unless the whole request is on screen, and sends the request as it
//   was shown with the Allow (`seen`), for the engine to check.
import { EngineError } from '../protocol/types';
import type * as P from '../protocol/types';
import type { App, AwayHook } from '../state/app.svelte';
import type { EngineStatus } from '../engine/engine';
import type { ThreadView } from '../state/thread.svelte';
import { knownShell } from '../shell/index';
import { WO } from '../words-offline';
import { decodeCopy, encodeCopy, keepThread, searchCopy, type KeptThread } from './copy';
import { keepFor, type Keep } from './keep';
import { Outbox, WAITS, type OutEntry, type OutMethod, type Settled } from './outbox.svelte';
import { wholeOnScreen } from './whole';

const SAVE_FIRST = 2000;
const SAVE_EVERY = 10_000;
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v)) as T;

export class Away implements AwayHook {
  readonly outbox: Outbox;
  /** The lists on screen came from the copy, not from the computer. */
  fromCopy = $state(false);
  /** Since when the computer has not been heard from, while it is away; 0 while it is there. */
  since = $state(0);
  /** Threads opened while away that the copy did not keep. */
  notKept = $state.raw<Set<string>>(new Set());
  private synced = false;
  private heard = 0;
  private kept: KeptThread[] = [];
  private timer: ReturnType<typeof setTimeout> | undefined;
  private lastSave = 0;
  private writing = false;
  private offHide = () => {};
  /** Forgotten: nothing is written again. */
  private gone = false;

  constructor(
    readonly app: App,
    private keep: Keep,
  ) {
    this.outbox = new Outbox({
      call: (m, p) => app.engine.call(m as never, p as never),
      reachable: (m) => this.reachable(m),
      read: () => keep.read('outbox'),
      write: (t) => keep.write('outbox', t),
      now: () => Date.now(),
      settled: (e, h) => this.settled(e, h),
    });
    if (typeof document !== 'undefined') {
      const hide = () => {
        if (document.hidden) void this.saveNow();
      };
      document.addEventListener('visibilitychange', hide);
      this.offHide = () => document.removeEventListener('visibilitychange', hide);
    }
  }

  /** At launch: the copy, shown on a phone while nothing live is there yet. */
  async boot() {
    const c = decodeCopy(await this.keep.read('copy'), Date.now());
    if (c) {
      this.kept = c.threads;
      this.heard = c.heard;
      if (this.app.client && !this.app.info) {
        this.app.showCopy(c.snap);
        this.fromCopy = true;
        this.since = c.heard;
      }
    }
    if (this.app.info && this.app.status === 'open' && !this.fromCopy) this.live();
  }

  // ---------- AwayHook ----------
  /** A phone showing what it had: the computer is not answering, or not yet. */
  get offline() {
    const a = this.app;
    return a.client && !a.demo && a.status !== 'open' && (this.fromCopy || !!a.info);
  }
  waitingIn(threadId: string) {
    return this.outbox.forThread(threadId);
  }
  /** After a live sync. */
  live() {
    this.fromCopy = false;
    this.synced = true;
    this.heard = Date.now();
    this.since = 0;
    if (this.notKept.size) this.notKept = new Set();
    this.touch();
    this.outbox.pump();
  }
  /** Something it holds changed (an event came). */
  touch() {
    this.heard = Date.now();
    if (this.outbox.entries.length) this.outbox.pump();
    if (this.timer || this.fromCopy || this.gone) return;
    // A computer loads this a while after its first content (app.svelte.ts): its first copy is kept then, at once,
    // so no timer is left running while the page rests (lane fix: the idle checks of every screen saw one).
    if (!this.lastSave && !this.app.client) return void this.saveNow();
    const wait = Math.max(SAVE_FIRST, SAVE_EVERY - (Date.now() - this.lastSave));
    this.timer = setTimeout(() => {
      this.timer = undefined;
      void this.saveNow();
    }, wait);
  }
  status(s: EngineStatus) {
    if (s !== 'open') {
      this.synced = false;
      if (!this.since) this.since = this.heard || Date.now();
    }
    if (s === 'removed' || s === 'unpaired') void this.forget();
  }
  /** A thread opened while the computer is away (or after its open failed): from the copy. True when handled. */
  open(v: ThreadView, failed: boolean) {
    const s = this.app.shells.get(v.id);
    const away = this.offline || (failed && !this.reachable(s?.machineId));
    if (!away) return false;
    const k = this.kept.find((t) => t.id === v.id);
    if (k) {
      v.load(clone(k.d));
      return true;
    }
    if (!this.offline || !s) return false;
    // Not kept: an empty page that says so (OfflineLine).
    v.load({ shell: s, entries: [], pending: [], queue: [] });
    this.notKept = new Set([...this.notKept, v.id]);
    return true;
  }
  keepView(v: ThreadView) {
    const shell = this.app.shells.get(v.id);
    if (!v.loaded || !shell || this.fromCopy || this.gone || this.notKept.has(v.id) || this.offline) return;
    this.kept = keepThread(this.kept, v.id, { shell, entries: v.entries, pending: v.pending, queue: v.queue, ...(v.more ? { more: true } : {}) }, Date.now());
    this.touch();
  }
  /** A call that can wait, through the outbox. Resolves with the reply, or WAITS (said in a toast) when it waits. */
  async out(method: string, params: Record<string, unknown>, threadId: string, text?: string): Promise<unknown> {
    const machineId = this.app.shells.get(threadId)?.machineId;
    const name = this.nameOf(machineId);
    const here = this.reachable(machineId);
    let m = method as OutMethod;
    if (!here && m === 'thread.send' && (params.attachments as unknown[] | undefined)?.length) throw new EngineError('unavailable', WO.filesNeed(name));
    // A steer made while away waits as a send.
    if (!here && m === 'thread.steer') m = 'thread.send';
    const r = await this.outbox.put(m, params, { threadId, ...(machineId ? { machineId } : {}), ...(text ? { text } : {}), what: this.whatOf(m, params, threadId, text) });
    // Round 26 (Sam's 33): a thread's own waiting line over its box says it (WaitLine), so no toast covers that line.
    if (r === WAITS && (here || !this.app.shells.has(threadId))) this.app.warn(WO.waits(name));
    return r;
  }
  /** An answer to what waits in a thread. 'no': refused here (an Allow while away without the whole request seen). */
  async answer(s: P.ThreadShell, pd: P.Pending, params: P.AnswerRequestParams | P.AnswerQuestionParams): Promise<'ok' | 'waits' | 'no'> {
    const name = this.nameOf(s.machineId);
    let p: Record<string, unknown> = { ...params };
    if ('decision' in params && params.decision === 'allow' && !this.reachable(s.machineId)) {
      if (pd.type !== 'request' || !wholeOnScreen()) {
        this.app.warn(WO.allowNeeds(name));
        return 'no';
      }
      p = { ...p, seen: clone(pd) };
    }
    const text = 'text' in params ? params.text : undefined;
    const r = await this.outbox.put('pending.answer', p, { threadId: s.id, ...(s.machineId ? { machineId: s.machineId } : {}), ...(text ? { text } : {}), what: this.whatOf('pending.answer', p, s.id, text, pd) });
    return r === WAITS ? 'waits' : 'ok';
  }
  /** The words for an answer that waits, shown where its keys were. */
  answerWaits(s: P.ThreadShell, allow: boolean) {
    const name = this.nameOf(s.machineId);
    return allow ? WO.allowWaits(name) : WO.answerWaits(name);
  }
  /** A failure said in words when the computer is away. True when said. */
  fail(e: unknown) {
    if (!this.offline) return false;
    if (e instanceof EngineError && e.code !== 'internal') return false;
    this.app.warn(WO.cantNow(this.nameOf(undefined)));
    return true;
  }
  /** Search while the phone is away: from the copy. */
  search(query: string, limit: number): P.SearchHit[] | null {
    if (!this.offline) return null;
    const a = this.app;
    return searchCopy({ snap: { seq: 0, engine: a.info!, machines: a.machines, agents: a.agents, projects: a.projects, threads: [...a.shells.values()], usage: a.usage }, threads: this.kept }, query, limit);
  }
  dispose() {
    clearTimeout(this.timer);
    this.timer = undefined;
    this.offHide();
    this.outbox.dispose();
  }

  // ---------- the rest ----------
  /** The connection is open, the app synced on it, and the computer the thread is on online. */
  reachable(machineId: string | undefined) {
    const a = this.app;
    if (a.status !== 'open' || this.fromCopy || !this.synced) return false;
    const m = machineId ? a.machine(machineId) : undefined;
    return !m || m.self || m.online;
  }
  /** A computer's name for the words: the thread's computer, else the one the phone is paired with. */
  nameOf(machineId: string | undefined) {
    const a = this.app;
    const m = machineId ? a.machine(machineId) : undefined;
    if (m && !m.self) return m.name;
    return a.machineName || a.machines.find((x) => x.self)?.name || m?.name || 'your computer';
  }
  private whatOf(m: OutMethod, p: Record<string, unknown>, threadId: string, text?: string, pd?: P.Pending): string | undefined {
    const queued = () => {
      const q = this.app.detail?.id === threadId ? this.app.detail.queue.find((x) => x.id === p.queuedId) : undefined;
      return q?.text ?? '';
    };
    switch (m) {
      case 'pending.answer':
        if (p.decision === 'deny') return WO.deny;
        if (p.decision === 'allow') return p.scope === 'thread' ? WO.allowThread : p.scope === 'project' ? WO.allowProject : WO.allowOnce;
        if (pd?.type === 'question' && p.choiceId) return WO.answer(pd.choices.find((c) => c.id === p.choiceId)?.title ?? '');
        return WO.answer(text ?? '');
      case 'thread.unqueue':
        return WO.unqueue(queued());
      case 'thread.requeue':
        return WO.requeue(typeof p.text === 'string' ? p.text : queued());
      case 'thread.sendNow':
        return WO.sendNow(queued());
      default:
        return undefined;
    }
  }
  private settled(e: OutEntry, how: Settled) {
    const name = this.nameOf(e.machineId);
    if (how === 'done') this.app.say(WO.went(name));
    else if (how === 'changed') this.app.warn(WO.changed(name));
    else if (how === 'gone') this.app.warn(WO.gone);
    else this.app.warn(WO.refusedNote(name));
  }
  /** Writes the copy now: the lists, and the thread showing among the kept ones. */
  async saveNow() {
    clearTimeout(this.timer);
    this.timer = undefined;
    const a = this.app;
    if (!a.info || this.fromCopy || a.demo || this.writing || this.gone) return;
    this.writing = true;
    try {
      const now = Date.now();
      const d = a.detail;
      const shell = d ? a.shells.get(d.id) : undefined;
      if (d?.loaded && shell && !this.notKept.has(d.id)) this.kept = keepThread(this.kept, d.id, { shell, entries: d.entries, pending: d.pending, queue: d.queue, ...(d.more ? { more: true } : {}) }, now);
      const snap: P.Snapshot = { seq: 0, engine: a.info, machines: a.machines, agents: a.agents, projects: a.projects, threads: [...a.shells.values()], usage: a.usage, ...(a.settings ? { settings: a.settings } : {}) };
      const machineName = a.machineName || a.machines.find((m) => m.self)?.name || '';
      await this.keep.write('copy', encodeCopy({ v: 1, at: now, heard: this.heard || now, machineName, snap, threads: this.kept }));
      this.lastSave = Date.now();
    } finally {
      this.writing = false;
    }
  }
  /** The computer is forgotten, or removed this phone: the copy and the outbox go. */
  async forget() {
    this.gone = true;
    clearTimeout(this.timer);
    this.timer = undefined;
    this.kept = [];
    await this.outbox.clear();
    await this.keep.clear();
  }
}

/** Made when the App connects: its keep from the shell, its outbox loaded, its copy shown on a phone. */
export async function startAway(app: App, keep?: Keep) {
  const k = keep ?? keepFor(knownShell, app.client ? 'client' : 'host', new URLSearchParams(typeof location === 'undefined' ? '' : location.search));
  const a = new Away(app, k);
  await a.outbox.whenReady();
  app.away = a;
  await a.boot();
  return a;
}
