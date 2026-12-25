// The engine as the UI sees it: one method per protocol method, and a way to listen to events.
// Everything in the UI depends on this interface only. MockEngine implements it in memory; the Tauri lane adds
// a TauriEngine that carries the same frames to lumen-engine through lumen-client.
import type * as P from '../protocol/types';

export type EventListener = (frame: P.EventFrame) => void;
export type StatusListener = (status: EngineStatus) => void;
/**
 * The connection's state. On a computer (a host): connecting, open, closed. On a phone (a client, REMOTE.md) also:
 * 'unpaired' (paired: false, no computer to reach), 'unreachable' (paired, the computer does not answer) and
 * 'removed' (the computer answered hello with unauthorized: it removed this device). 'connected' is read as 'open'.
 */
export type EngineStatus = 'connecting' | 'open' | 'closed' | 'unpaired' | 'unreachable' | 'removed';

/** What a transport may report, in any of the forms REMOTE.md's words allow, made one EngineStatus. */
export function readStatus(s: unknown): EngineStatus {
  if (s && typeof s === 'object') {
    const o = s as { paired?: unknown; status?: unknown; removed?: unknown };
    if (o.removed === true) return 'removed';
    if (o.paired === false) return 'unpaired';
    if ('status' in o) return readStatus(o.status);
  }
  switch (s) {
    case 'open':
    case 'connected':
      return 'open';
    case 'connecting':
    case 'closed':
    case 'unreachable':
    case 'removed':
      return s;
    case 'unpaired':
    case 'paired: false':
    case 'not-paired':
      return 'unpaired';
    default:
      return 'closed';
  }
}

export interface Engine {
  hello(p: P.Params<'hello'>): Promise<P.Reply<'hello'>>;
  sync(): Promise<P.Snapshot>;
  agentsRefresh(): Promise<void>;
  projectAdd(p: P.Params<'project.add'>): Promise<P.Reply<'project.add'>>;
  projectUpdate(p: P.Params<'project.update'>): Promise<void>;
  projectRemove(p: P.Params<'project.remove'>): Promise<void>;
  threadCreate(p: P.Params<'thread.create'>): Promise<P.Reply<'thread.create'>>;
  threadOpen(p: P.Params<'thread.open'>): Promise<P.ThreadDetail>;
  threadClose(p: P.Params<'thread.close'>): Promise<void>;
  threadSend(p: P.Params<'thread.send'>): Promise<P.Reply<'thread.send'>>;
  threadStop(p: P.Params<'thread.stop'>): Promise<void>;
  threadRetry(p: P.Params<'thread.retry'>): Promise<void>;
  threadUpdate(p: P.Params<'thread.update'>): Promise<void>;
  threadUnqueue(p: P.Params<'thread.unqueue'>): Promise<void>;
  threadDelete(p: P.Params<'thread.delete'>): Promise<void>;
  pendingAnswer(p: P.Params<'pending.answer'>): Promise<void>;
  reviewGet(p: P.Params<'review.get'>): Promise<P.Review>;
  reviewLines(p: P.Params<'review.lines'>): Promise<P.Reply<'review.lines'>>;
  reviewViewed(p: P.Params<'review.viewed'>): Promise<void>;
  reviewSend(p: P.Params<'review.send'>): Promise<void>;
  usageRefresh(): Promise<void>;
  // other devices (REMOTE.md): local only on a computer
  remoteGet(): Promise<P.RemoteState>;
  remoteSet(p: P.Params<'remote.set'>): Promise<P.RemoteState>;
  remotePairStart(): Promise<P.RemoteState>;
  remotePairCancel(): Promise<P.RemoteState>;
  deviceUpdate(p: P.Params<'device.update'>): Promise<void>;
  deviceRemove(p: P.Params<'device.remove'>): Promise<void>;
  /** On a phone: try to reach the computer now (Try again). A transport without it tries by itself. */
  reconnect?(): void;
  /** Any method by name: round 2's methods (PROTOCOL-2.md) are called this way. */
  call<M extends P.Method>(method: M, params: P.Params<M>): Promise<P.Reply<M>>;

  /** Every event frame this connection receives, in order. Returns a function that stops listening. */
  listen(fn: EventListener): () => void;
  /** Connection state, so the UI can say when the engine is gone and resync when it is back. */
  onStatus(fn: StatusListener): () => void;
  close(): void;
}

/**
 * Every named method carried over one request function. An implementation only has to move frames:
 * `request` sends `{id, method, params}` and resolves with `ok` or rejects with an EngineError.
 */
export abstract class FrameEngine implements Engine {
  protected abstract request<M extends P.Method>(method: M, params: P.Params<M>): Promise<P.Reply<M>>;
  abstract listen(fn: EventListener): () => void;
  abstract onStatus(fn: StatusListener): () => void;
  abstract close(): void;

  /** Any method by name: what a wrapper that forwards to another engine needs. */
  call<M extends P.Method>(method: M, params: P.Params<M>): Promise<P.Reply<M>> {
    return this.request(method, params);
  }
  private async none<M extends P.Method>(m: M, p: P.Params<M>) {
    await this.request(m, p);
  }
  hello(p: P.Params<'hello'>) {
    return this.request('hello', p);
  }
  sync() {
    return this.request('sync', {});
  }
  agentsRefresh() {
    return this.none('agents.refresh', {});
  }
  projectAdd(p: P.Params<'project.add'>) {
    return this.request('project.add', p);
  }
  projectUpdate(p: P.Params<'project.update'>) {
    return this.none('project.update', p);
  }
  projectRemove(p: P.Params<'project.remove'>) {
    return this.none('project.remove', p);
  }
  threadCreate(p: P.Params<'thread.create'>) {
    return this.request('thread.create', p);
  }
  threadOpen(p: P.Params<'thread.open'>) {
    return this.request('thread.open', p);
  }
  threadClose(p: P.Params<'thread.close'>) {
    return this.none('thread.close', p);
  }
  threadSend(p: P.Params<'thread.send'>) {
    return this.request('thread.send', p);
  }
  threadStop(p: P.Params<'thread.stop'>) {
    return this.none('thread.stop', p);
  }
  threadRetry(p: P.Params<'thread.retry'>) {
    return this.none('thread.retry', p);
  }
  threadUpdate(p: P.Params<'thread.update'>) {
    return this.none('thread.update', p);
  }
  threadUnqueue(p: P.Params<'thread.unqueue'>) {
    return this.none('thread.unqueue', p);
  }
  threadDelete(p: P.Params<'thread.delete'>) {
    return this.none('thread.delete', p);
  }
  pendingAnswer(p: P.Params<'pending.answer'>) {
    return this.none('pending.answer', p);
  }
  reviewGet(p: P.Params<'review.get'>) {
    return this.request('review.get', p);
  }
  reviewLines(p: P.Params<'review.lines'>) {
    return this.request('review.lines', p);
  }
  reviewViewed(p: P.Params<'review.viewed'>) {
    return this.none('review.viewed', p);
  }
  reviewSend(p: P.Params<'review.send'>) {
    return this.none('review.send', p);
  }
  usageRefresh() {
    return this.none('usage.refresh', {});
  }
  remoteGet() {
    return this.request('remote.get', {});
  }
  remoteSet(p: P.Params<'remote.set'>) {
    return this.request('remote.set', p);
  }
  remotePairStart() {
    return this.request('remote.pair.start', {});
  }
  remotePairCancel() {
    return this.request('remote.pair.cancel', {});
  }
  deviceUpdate(p: P.Params<'device.update'>) {
    return this.none('device.update', p);
  }
  deviceRemove(p: P.Params<'device.remove'>) {
    return this.none('device.remove', p);
  }
}
