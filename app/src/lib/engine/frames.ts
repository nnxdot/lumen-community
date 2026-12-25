// What a frame transport shares, for the engines that carry the protocol's frames to a real lumen-engine
// (WsEngine in a browser for development, TauriEngine inside the app): ids, waiting replies, listeners, and
// requests held until the first connection is up.
import { visibleInterval } from '../ui/visible-interval';
import type * as P from '../protocol/types';
import { EngineError } from '../protocol/types';
import { FrameEngine, readStatus, type EngineStatus, type EventListener, type StatusListener } from './engine';
import { HEARTBEAT_AFTER_MS, LIMIT_MS, PING_MS, STOPPED_ANSWERING, limitFor, limitScale, retryable, tookTooLong } from './limits';

interface Waiting {
  resolve: (v: unknown) => void;
  reject: (e: unknown) => void;
  /** Round 16 (recover): when it was sent, and whether it is the heartbeat's own ping. */
  at: number;
  ping?: boolean;
}
/** A call given up on after its time limit (limits.ts). */
const TIMED_OUT = 'timed-out';

export abstract class FrameTransport extends FrameEngine {
  private nextId = 1;
  private waiting = new Map<number, Waiting>();
  private events = new Set<EventListener>();
  private statuses = new Set<StatusListener>();
  protected status: EngineStatus = 'connecting';
  protected closedForGood = false;

  private waitForFirstConnection() {
    return new Promise<void>((resolve, reject) => {
      const timer = setTimeout(() => {
        off();
        reject(new EngineError('unavailable', STOPPED_ANSWERING));
      }, LIMIT_MS);
      const off = this.onStatus(s => {
        clearTimeout(timer);
        off();
        if (s === 'open') resolve();
        else reject(new EngineError('internal', 'disconnected'));
      });
    });
  }

  /** Sends one request frame; false when there is no connection. */
  protected abstract send(frame: P.RequestFrame): boolean | Promise<boolean>;

  protected async request<M extends P.Method>(method: M, params: P.Params<M>): Promise<P.Reply<M>> {
    // Before the first connection, a request waits for it; after that, a request with no connection fails at once
    // and the app resyncs when the status says open again.
    if (!this.generation && this.status === 'connecting') {
      await this.waitForFirstConnection();
      if (this.generation !== 1) throw new EngineError('internal', 'disconnected');
    }
    if (this.closedForGood) throw new EngineError('internal', 'closed');
    if (this.status !== 'open') throw new EngineError('internal', 'disconnected');
    const generation = this.generation;
    // Round 16 (recover): every call has a time limit; a read that timed out is sent once more.
    const limit = limitFor(method, limitScale());
    try {
      return await this.once(method, params, limit);
    } catch (e) {
      if (!(e instanceof EngineError && (e as EngineError & { why?: string }).why === TIMED_OUT) || !retryable(method) || this.closedForGood) throw e;
      await new Promise((r) => setTimeout(r, 500));
      if (this.closedForGood || generation !== this.generation) throw new EngineError('internal', 'disconnected');
      return await this.once(method, params, limit);
    }
  }

  private async once<M extends P.Method>(method: M, params: P.Params<M>, limit: number): Promise<P.Reply<M>> {
    const id = this.nextId++;
    const reply = new Promise<P.Reply<M>>((resolve, reject) => {
      const timer = setTimeout(() => {
        if (!this.waiting.delete(id)) return;
        const e = new EngineError('unavailable', tookTooLong(limit)) as EngineError & { why?: string };
        e.why = TIMED_OUT;
        reject(e);
      }, limit);
      this.waiting.set(id, {
        resolve: (v) => (clearTimeout(timer), resolve(v as P.Reply<M>)),
        reject: (e) => (clearTimeout(timer), reject(e)),
        at: Date.now(),
      });
    });
    this.watch();
    // The IPC invocation itself can get stuck. The reply timer must still
    // settle the caller, even if send never reports that it queued the frame.
    void this.dispatch({ id, method, params } as P.RequestFrame);
    return reply;
  }

  protected pending(id: number) {
    return !this.closedForGood && this.waiting.has(id);
  }

  private async dispatch(frame: P.RequestFrame) {
    const id = frame.id;
    try {
      if (await this.send(frame)) return;
    } catch {
      // A closed socket can also throw during send.
    }
    if (this.waiting.get(id)?.ping) {
      this.waiting.get(id)?.resolve(false);
      this.waiting.delete(id);
    } else {
      this.waiting.get(id)?.reject(new EngineError('internal', 'not connected'));
      this.waiting.delete(id);
    }
  }

  // ---------- Round 16 (recover): the heartbeat while something waits ----------
  private beat: ReturnType<typeof setTimeout> | undefined;
  private misses = 0;
  private probing = false;
  private generation = 0;
  private lastFrame = Date.now();
  private received = 0;
  private stopWatch?: () => void;

  /** An open native socket can silently lose its return path with no RPC
   * outstanding. Check only visible, quiet streams. Real frames count as life. */
  protected watchStream(refreshStatus: () => void) {
    this.stopWatch = visibleInterval(() => {
      const quiet = Date.now() - this.lastFrame;
      if (this.status === 'open' && quiet >= 12_000) void this.look(true);
      // A missing first status leaves no open connection to probe. Ask the
      // shell to repeat its status after pending startup requests expire.
      if (this.status === 'connecting' && quiet >= LIMIT_MS) {
        this.lastFrame = Date.now();
        refreshStatus();
      }
    }, 12_000);
  }
  /** The heartbeat found the engine not answering; it goes on asking until it answers again. */
  protected stalled = false;

  /** Starts the heartbeat's next look, if none is due and something waits (or the engine was found not answering). */
  private watch(after = HEARTBEAT_AFTER_MS) {
    if (this.beat !== undefined || this.closedForGood) return;
    if (!this.stalled && ![...this.waiting.values()].some((w) => !w.ping)) return;
    this.beat = setTimeout(() => {
      this.beat = undefined;
      void this.look();
    }, after);
  }

  /** One look: is a call waiting longer than HEARTBEAT_AFTER? Then ask the engine whether it is there. */
  private async look(quiet = false): Promise<void> {
    if (this.closedForGood || this.probing) return;
    const old = Date.now() - HEARTBEAT_AFTER_MS;
    if (!quiet && !this.stalled && ![...this.waiting.values()].some((w) => !w.ping && w.at <= old)) return this.watch();
    const generation = this.generation;
    const started = this.received;
    this.probing = true;
    const answered = await this.ping();
    this.probing = false;
    if (this.closedForGood) return;
    if (generation !== this.generation || (quiet && typeof document !== 'undefined' && document.hidden)) {
      this.misses = 0;
      return this.watch();
    }
    if (answered || (!this.stalled && this.received !== started)) {
      this.misses = 0;
      if (this.stalled) {
        this.stalled = false;
        this.backAgain();
      }
      return this.watch();
    }
    this.misses += 1;
    if (quiet && this.misses === 1) return this.look(true);
    if (this.misses >= 2 && !this.stalled) {
      this.stalled = true;
      // What waits will not be answered: each ends with the reason, and the app says it is reconnecting.
      for (const [id, w] of this.waiting) if (!w.ping) (this.waiting.delete(id), w.reject(new EngineError('unavailable', STOPPED_ANSWERING)));
      this.stoppedAnswering();
    }
    this.watch(this.stalled ? PING_MS : 0);
  }

  /** `engine.ping`, answered by the engine at once beside anything else; an older engine's "no method" is an answer. */
  private async ping(): Promise<boolean> {
    const id = this.nextId++;
    const answer = new Promise<boolean>((resolve) => {
      const timer = setTimeout(() => (this.waiting.delete(id), resolve(false)), PING_MS);
      this.waiting.set(id, { resolve: (ok) => (clearTimeout(timer), resolve(ok !== false)), reject: (e) => (clearTimeout(timer), resolve(!(e instanceof EngineError) || e.message !== 'disconnected')), at: Date.now(), ping: true });
    });
    void this.dispatch({ id, method: 'engine.ping', params: {} } as unknown as P.RequestFrame);
    return answer;
  }

  /** The engine stopped answering on a connection that seems up: said as a closed connection until it answers. A
   *  transport may also drop the connection to make a new one (WsEngine). */
  protected stoppedAnswering() {
    this.setStatus('closed');
  }
  /** It answers again: open, so the app reads everything again (App.resync). */
  protected backAgain() {
    this.setStatus('open');
  }

  /** A frame from the engine: a reply or an event, in the order they were sent. */
  protected receive(frame: unknown) {
    this.lastFrame = Date.now();
    this.received++;
    this.misses = 0;
    const f = frame as Partial<P.ReplyFrame> & Partial<P.EventFrame>;
    if (typeof f.id === 'number') {
      const w = this.waiting.get(f.id);
      if (!w) return;
      this.waiting.delete(f.id);
      if ('err' in f && f.err) w.reject(new EngineError(f.err.code, f.err.message));
      else w.resolve('ok' in f ? f.ok : {});
      return;
    }
    if (typeof f.event === 'string' && typeof f.seq === 'number') for (const l of this.events) l(f as P.EventFrame);
  }

  /** The connection's state, in any form readStatus takes ('connected', {paired: false}, …). */
  protected setStatus(raw: EngineStatus | string | object) {
    const s = readStatus(raw);
    if (s !== 'open' && (s !== 'connecting' || this.status === 'open')) {
      // Nothing answers the requests of a connection that is gone (the heartbeat's own ping goes on).
      for (const [id, w] of this.waiting) if (!w.ping) (this.waiting.delete(id), w.reject(new EngineError('internal', 'disconnected')));
    }
    // A connection made again is a fresh start for the heartbeat too.
    if (s === 'open' && this.status !== 'open') (this.stalled = false), (this.misses = 0);
    if (s === this.status) return;
    this.generation++;
    this.lastFrame = Date.now();
    this.status = s;
    for (const l of this.statuses) l(s);
  }

  listen(fn: EventListener) {
    this.events.add(fn);
    return () => void this.events.delete(fn);
  }
  onStatus(fn: StatusListener) {
    this.statuses.add(fn);
    return () => void this.statuses.delete(fn);
  }
  close() {
    this.closedForGood = true;
    this.stopWatch?.();
    clearTimeout(this.beat);
    this.beat = undefined;
    this.setStatus('closed');
  }
}
