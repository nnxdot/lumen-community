// REMOTE.md "The outbox" (round 9, THREAD-42): a message, a queue change or an answer made while its computer cannot
// be reached waits on this device and goes when it can: kept first, in order (one at a time for each computer), and
// once only (each carries a sendId the engine keeps). Online it is the same path: kept, then tried at once, so a
// connection that drops in the middle of a send leaves a message that goes once, not words to send again.
//
// What it never does: send again one that was refused, send one made more than 13 days ago (the engine remembers a
// sendId for 14), or say a message that may have arrived is unsent.
import { EngineError } from '../protocol/types';

export type OutMethod = 'thread.send' | 'thread.steer' | 'thread.sendNow' | 'thread.requeue' | 'thread.unqueue' | 'pending.answer';
export const OUT_METHODS: readonly OutMethod[] = ['thread.send', 'thread.steer', 'thread.sendNow', 'thread.requeue', 'thread.unqueue', 'pending.answer'];
/** waiting: not tried, or tried with no answer (maybe), or told to try again. sending: being tried. refused: the
 *  engine said no (its words in why). old: made more than 13 days ago and never delivered: not sent. */
export type OutState = 'waiting' | 'sending' | 'refused' | 'old';
export interface OutEntry {
  sid: string;
  method: OutMethod;
  /** The method's params, without the sendId. */
  params: Record<string, unknown>;
  threadId: string;
  /** The computer the thread is on, when it is known. */
  machineId?: string;
  made: number;
  state: OutState;
  /** A try got no answer: it may be there already, so it cannot be cancelled. */
  maybe?: boolean;
  /** Answers that said to try again while the computer was there. */
  tries?: number;
  /** Not tried again before this. */
  retryAt?: number;
  /** The engine's words for a refusal. */
  why?: string;
  /** Its words, for Copy: a message's text, an answer's words. */
  text?: string;
  /** What it is, in words, for a queue change or an answer ("Allow once"). */
  what?: string;
}
/** put()'s answer for one that was kept to go later: a string, which a reply never is. */
export const WAITS = 'waits' as const;
export type Settled = 'done' | 'refused' | 'gone' | 'changed';
export interface OutboxDeps {
  call(method: OutMethod, params: Record<string, unknown>): Promise<unknown>;
  /** The connection is open and synced, and this computer is online. */
  reachable(machineId: string | undefined): boolean;
  read(): Promise<string | null>;
  write(text: string): Promise<boolean>;
  now(): number;
  /** One that went later was done, refused, found gone or found changed. */
  settled?(e: OutEntry, how: Settled, reply?: unknown): void;
  /** A timer, for the tests' own clocks. */
  later?(fn: () => void, ms: number): () => void;
}
export const OLD_MS = 13 * 24 * 3600 * 1000;
/** Pauses before trying again after an answer that says to; three such answers while the computer is there refuse it. */
export const RETRY_MS = [2000, 4000];
export const TRIES = 3;

/** 16 random bytes, base64url: 22 characters. */
export function newSendId(): string {
  const b = new Uint8Array(16);
  crypto.getRandomValues(b);
  let s = '';
  for (const x of b) s += String.fromCharCode(x);
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

/** What an error means for the outbox. transport: no answer (the connection is gone). again: the engine says to
 *  try again later. changed: an Allow whose request is not the one shown. gone: a queue change whose message has gone. */
export function classify(e: unknown, method: OutMethod): 'transport' | 'again' | 'refused' | 'changed' | 'gone' {
  if (!(e instanceof EngineError)) return 'transport';
  if (e.code === 'internal' || e.code === 'unavailable') return 'again';
  if (e.code === 'conflict' && /^changed:/.test(e.message)) return 'changed';
  if (e.code === 'not-found' && (method === 'thread.unqueue' || method === 'thread.requeue' || method === 'thread.sendNow')) return 'gone';
  return 'refused';
}
const TRANSPORT = /^(not connected|disconnected|closed)$/;

export class Outbox {
  entries = $state.raw<OutEntry[]>([]);
  /** The computers whose head is being tried now. */
  private busy = new Set<string>();
  private stopTimer: (() => void) | null = null;
  private timerAt = 0;
  private ready: Promise<void>;
  /** Writes in order, each after the one before. */
  private writing: Promise<boolean> = Promise.resolve(true);

  constructor(private d: OutboxDeps) {
    this.ready = this.load();
  }

  private async load() {
    let list: OutEntry[] = [];
    try {
      const t = await this.d.read();
      const v = t ? (JSON.parse(t) as { v?: number; entries?: OutEntry[] }) : null;
      if (v && v.v === 1 && Array.isArray(v.entries)) list = v.entries.filter((e) => e && typeof e.sid === 'string' && OUT_METHODS.includes(e.method));
    } catch {
      list = [];
    }
    const now = this.d.now();
    // One that was being tried when the app stopped may be there already.
    this.entries = list.map((e) => (e.state === 'sending' ? { ...e, state: 'waiting' as const, maybe: true } : e)).map((e) => this.aged(e, now));
  }
  /** Loaded from storage. */
  whenReady() {
    return this.ready;
  }

  private aged(e: OutEntry, now: number): OutEntry {
    return e.state === 'waiting' && now - e.made > OLD_MS ? { ...e, state: 'old' } : e;
  }
  private key(e: OutEntry) {
    return e.machineId ?? '';
  }
  private save(list: OutEntry[]): Promise<boolean> {
    const text = JSON.stringify({ v: 1, entries: list });
    this.writing = this.writing.then(() => this.d.write(text).catch(() => false));
    return this.writing;
  }
  private async set(list: OutEntry[]) {
    this.entries = list;
    return this.save(list);
  }
  private replace(sid: string, f: (e: OutEntry) => OutEntry | null) {
    const out: OutEntry[] = [];
    for (const e of this.entries) {
      if (e.sid !== sid) out.push(e);
      else {
        const n = f(e);
        if (n) out.push(n);
      }
    }
    return this.set(out);
  }

  get(sid: string) {
    return this.entries.find((e) => e.sid === sid);
  }
  forThread(threadId: string) {
    return this.entries.filter((e) => e.threadId === threadId);
  }
  /** The ones that still wait to go (not refused, not too old). */
  get waiting() {
    return this.entries.filter((e) => e.state === 'waiting' || e.state === 'sending');
  }

  /**
   * Kept first, then tried at once when its computer is there and nothing of that computer's is ahead of it.
   * Resolves with the engine's reply when it went at once, or WAITS when it waits; rejects with the engine's refusal
   * when it was refused at once (then it is not kept, and the caller gives the words back as before), and with an
   * `internal` error when it could not be kept (nothing was sent).
   */
  async put(method: OutMethod, params: Record<string, unknown>, meta: { threadId: string; machineId?: string; text?: string; what?: string }): Promise<unknown> {
    await this.ready;
    const { sendId: _, ...rest } = params;
    // Round 26 (Sam's 33): one answer to a request, however often it is given. Her picture showed two "Allow once"
    // that waited for the same request: the request stays in the copy while its answer waits, so it was asked and
    // answered again (another visit to the thread, the Inbox's keys). The newest words take the first one's place
    // while it can still be cancelled; once it may be there already, it is the one that goes and this one is not kept.
    const same = method === 'pending.answer' && typeof rest.id === 'string' ? this.entries.find((x) => x.method === 'pending.answer' && x.params.id === rest.id && (x.state === 'waiting' || x.state === 'sending')) : undefined;
    if (same) {
      if (same.state === 'waiting' && !same.maybe) {
        const { text, what } = meta;
        await this.replace(same.sid, (x) => {
          const { text: _t, what: _w, ...was } = x;
          return { ...was, params: rest, ...(text ? { text } : {}), ...(what ? { what } : {}) };
        });
      }
      this.pump();
      return WAITS;
    }
    const e: OutEntry = { sid: newSendId(), method, params: rest, threadId: meta.threadId, made: this.d.now(), state: 'waiting', ...(meta.machineId ? { machineId: meta.machineId } : {}), ...(meta.text ? { text: meta.text } : {}), ...(meta.what ? { what: meta.what } : {}) };
    if (!(await this.set([...this.entries, e]))) {
      this.entries = this.entries.filter((x) => x.sid !== e.sid);
      throw new EngineError('internal', 'could not be kept on this device');
    }
    const k = this.key(e);
    const head = this.head(k);
    if (head?.sid === e.sid && !this.busy.has(k) && this.d.reachable(e.machineId)) {
      const r = await this.attempt(e, true);
      this.pump();
      return r;
    }
    this.pump();
    return WAITS;
  }

  /** The first of a computer's that still waits: the next to go. */
  private head(k: string) {
    return this.entries.find((x) => this.key(x) === k && (x.state === 'waiting' || x.state === 'sending'));
  }

  /** Tries each computer's head that may go now. Called when the connection opens, a computer comes back, one is
   *  put, and when a pause before trying again is over. */
  pump() {
    const now = this.d.now();
    let next = Infinity;
    const keys = new Set(this.entries.map((e) => this.key(e)));
    for (const k of keys) {
      if (this.busy.has(k)) continue;
      const h = this.head(k);
      if (!h) continue;
      if (now - h.made > OLD_MS) {
        void this.replace(h.sid, (x) => ({ ...x, state: 'old' })).then(() => this.pump());
        continue;
      }
      if (!this.d.reachable(h.machineId)) continue;
      if (h.retryAt && h.retryAt > now) {
        next = Math.min(next, h.retryAt);
        continue;
      }
      void this.attempt(h, false).then(() => this.pump());
    }
    this.arm(next);
  }
  private arm(at: number) {
    if (at === Infinity) {
      this.stopTimer?.();
      this.stopTimer = null;
      this.timerAt = 0;
      return;
    }
    if (this.stopTimer && this.timerAt <= at) return;
    this.stopTimer?.();
    this.timerAt = at;
    const fire = () => {
      this.stopTimer = null;
      this.timerAt = 0;
      this.pump();
    };
    const ms = Math.max(0, at - this.d.now());
    if (this.d.later) this.stopTimer = this.d.later(fire, ms);
    else {
      const t = setTimeout(fire, ms);
      this.stopTimer = () => clearTimeout(t);
    }
  }

  /** One try. The answer decides: taken out (delivered, refused at once, gone, changed), refused and kept, or waiting. */
  private async attempt(e: OutEntry, first: boolean): Promise<unknown> {
    const k = this.key(e);
    this.busy.add(k);
    try {
      // Marked as being tried before it is sent: an app that stops now finds it "may be there" at its next start.
      await this.replace(e.sid, (x) => ({ ...x, state: 'sending' }));
      let reply: unknown;
      try {
        reply = await this.d.call(e.method, { ...e.params, sendId: e.sid });
      } catch (err) {
        return await this.failed(e, err, first);
      }
      await this.replace(e.sid, () => null);
      if (!first) this.d.settled?.(e, 'done', reply);
      return reply;
    } finally {
      this.busy.delete(k);
    }
  }

  private async failed(e: OutEntry, err: unknown, first: boolean): Promise<unknown> {
    const how = classify(err, e.method);
    const words = err instanceof Error ? err.message : String(err);
    if (how === 'transport' || (how === 'again' && err instanceof EngineError && err.code === 'internal' && TRANSPORT.test(err.message)) || (how === 'again' && !this.d.reachable(e.machineId))) {
      // No answer: it may be there already. It goes again, with the same sendId, when the computer is back.
      await this.replace(e.sid, (x) => ({ ...x, state: 'waiting', maybe: true }));
      return WAITS;
    }
    if (how === 'again') {
      const tries = (e.tries ?? 0) + 1;
      if (tries >= TRIES) {
        await this.replace(e.sid, (x) => ({ ...x, state: 'refused', why: words, tries, maybe: true, retryAt: undefined }));
        this.d.settled?.(e, 'refused');
        return WAITS;
      }
      const retryAt = this.d.now() + RETRY_MS[Math.min(tries - 1, RETRY_MS.length - 1)];
      await this.replace(e.sid, (x) => ({ ...x, state: 'waiting', maybe: true, tries, retryAt }));
      return WAITS;
    }
    if (first) {
      // Refused at once, online: nothing was done, and the caller gives the words back as before.
      await this.replace(e.sid, () => null);
      throw err;
    }
    if (how === 'refused') {
      await this.replace(e.sid, (x) => ({ ...x, state: 'refused', why: words }));
      this.d.settled?.(e, 'refused');
      return WAITS;
    }
    await this.replace(e.sid, () => null);
    this.d.settled?.(e, how);
    return WAITS;
  }

  /** Cancel: taken out before it is tried; never sent. Not for one that may be there already, or is being tried. */
  async cancel(sid: string) {
    const e = this.get(sid);
    if (!e || e.state !== 'waiting' || e.maybe) return false;
    await this.replace(sid, () => null);
    this.pump();
    return true;
  }
  /** Remove: a refused or too old one, out of the list. */
  async remove(sid: string) {
    const e = this.get(sid);
    if (!e || (e.state !== 'refused' && e.state !== 'old')) return false;
    await this.replace(sid, () => null);
    return true;
  }
  /** Everything, for a computer that is forgotten. */
  async clear() {
    await this.set([]);
  }
  dispose() {
    this.stopTimer?.();
    this.stopTimer = null;
  }
}

