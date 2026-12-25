// REMOTE.md "Once only" (round 9), as the engine does it (lumen-engine's once.rs): a message, a queue change or an
// answer that carries a sendId is done once and answered as the first time; an Allow with `seen` is allowed only while
// the request is still the one shown.
import type * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';

const ONCE = new Set(['thread.send', 'thread.steer', 'thread.sendNow', 'thread.requeue', 'thread.unqueue', 'pending.answer']);

/** JSON with its keys in order, to compare two objects field for field. */
function canon(v: unknown): string {
  if (Array.isArray(v)) return `[${v.map(canon).join(',')}]`;
  if (v && typeof v === 'object') return `{${Object.keys(v).sort().filter((k) => (v as Record<string, unknown>)[k] !== undefined).map((k) => `${JSON.stringify(k)}:${canon((v as Record<string, unknown>)[k])}`).join(',')}}`;
  return JSON.stringify(v);
}

export class MockOnce {
  private done = new Map<string, { method: string; on: string; reply: unknown }>();
  private doing = new Map<string, { method: string; on: string; p: Promise<unknown> }>();

  async run(method: string, params: unknown, pendings: () => Iterable<P.Pending>, go: () => Promise<unknown>): Promise<unknown> {
    const p = (params ?? {}) as Record<string, unknown>;
    if (method === 'pending.answer' && p.seen !== undefined) this.checkSeen(p, pendings);
    if (!ONCE.has(method) || p.sendId === undefined) return go();
    const sid = p.sendId;
    if (typeof sid !== 'string' || !/^[A-Za-z0-9_-]{8,64}$/.test(sid)) throw new EngineError('bad-request', 'sendId is 8 to 64 characters of A-Z, a-z, 0-9, _ and -');
    const on = String(p.id ?? '');
    for (;;) {
      const d = this.done.get(sid);
      if (d) {
        if (d.method !== method || d.on !== on) throw new EngineError('bad-request', 'that sendId was used for another request');
        return structuredClone(d.reply);
      }
      const g = this.doing.get(sid);
      if (g) {
        if (g.method !== method || g.on !== on) throw new EngineError('bad-request', 'that sendId was used for another request');
        try {
          return structuredClone(await g.p);
        } catch {
          continue;
        }
      }
      const pr = go();
      this.doing.set(sid, { method, on, p: pr });
      try {
        const reply = await pr;
        this.done.set(sid, { method, on, reply: structuredClone(reply) });
        return reply;
      } finally {
        this.doing.delete(sid);
      }
    }
  }

  private checkSeen(p: Record<string, unknown>, pendings: () => Iterable<P.Pending>) {
    if (p.decision !== 'allow') throw new EngineError('bad-request', 'seen goes with an Allow only');
    let now: P.Pending | undefined;
    for (const x of pendings()) if (x.id === p.id) now = x;
    if (!now) throw new EngineError('conflict', 'changed: the request no longer waits (it was answered or withdrawn). Nothing was allowed.');
    if (canon(now) !== canon(p.seen)) throw new EngineError('conflict', 'changed: the request is not the one that was on screen. Nothing was allowed.');
  }
}
