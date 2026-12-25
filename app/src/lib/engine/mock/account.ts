// The account in the MockEngine (docs/ACCOUNT.md), loaded the first time an account method is called. It behaves as
// lumen-engine does for the app: signing in shows a code and completes by itself a moment later (as if typed at
// GitHub), listing puts this computer first, a request for a code waits until Show a code or Not now, and the
// computer's own switches answer `unauthorized` to a phone. It never reaches the network.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { World } from './world';

interface Inside {
  w: World;
  opts: { client: boolean; still: boolean; account?: 'in' | 'out'; now: () => number };
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  later(fn: () => void, ms: number): void;
  doRemote(method: P.Method, q: Record<string, unknown>): unknown;
  remoteChanged(): void;
}

/** JOIN.md: Lumen's relay comes with the account (signed in: in use; signed out: waiting for a sign-in). */
function lumenRelay(m: Inside, signedIn: boolean) {
  const r = m.w.remote;
  r.lumenRelay = { on: r.lumenRelay?.on ?? true, ready: signedIn ? 'yes' : 'signed-out', ...(signedIn ? { address: 'relay.example' } : {}) };
  const own = r.relay && !r.relay.lumen;
  if (!own) r.relay = signedIn && r.lumenRelay.on ? { address: 'relay.example', hostId: r.relay?.hostId ?? 'q7m2xa4bzd5ce6gfh8jn9pqk3vtr2w4y', reach: r.enabled ? 'online' : 'off', lumen: true } : undefined;
  m.remoteChanged();
}

const LOCAL = new Set(['account.delete', 'account.list', 'account.answer']);
/** JOIN.md: the new phone's six digits in the mock, and the four its approval shows. */
export const MOCK_SIX = '482913';
const MOCK_FOUR = '4172';
const JOIN_ID = 'm3kq7r2xa4bzd5ce6gfh8jn9pq';
const SELF = 'k3vq7m2xa4bzd5ce6gfh8jn9pq';
/** r12-settings: the mock's own service stands for the one a build comes with. */
const BUILT_IN = 'relay.example';
const out = (service?: string): P.AccountState => ({ ...(service ? { service } : {}), ...(service === BUILT_IN ? { builtIn: true } : {}), listed: false, computers: [], asks: [] });
/** r12-settings: addresses that end a sign-in as a real service would, for the screen's each step. */
const ENDS: Record<string, P.AccountProblem> = { 'denied.example': 'denied', 'expired.example': 'expired', 'down.example': 'unreachable', 'busy.example': 'not-a-service' };

function selfCard(w: World, at: number): P.FoundComputer {
  const me = w.machines.find((m) => m.self);
  return { entryId: SELF, at, locked: false, name: me?.name ?? 'This computer', os: me?.os ?? 'mac', relay: { address: 'relay.example', hostId: 'abcdefghijklmnopqrstuvwxyz234567' }, self: true, joined: true };
}

function signedIn(w: World, now: number): P.AccountState {
  return {
    service: 'relay.example',
    builtIn: true,
    signedIn: { login: 'sam', provider: 'github', since: now - 86_400_000 },
    listed: true,
    computers: [
      selfCard(w, now - 3_600_000),
      { entryId: 'q8wr3ty4ui5op6as7df2gh3jk4', at: now - 7_200_000, locked: false, name: 'Studio PC', os: 'windows', self: false, joined: true },
      { entryId: 't2rw4yx6zab7cd8ef9gh2jk3mn', at: now - 86_400_000 * 3, locked: true, self: false, joined: false },
    ],
    asks: [{ id: 'p4qr5st6uv7wx2yz3ab4cd5ef6', kind: 'phone', code: 'K7Q4', at: now - 60_000, expiresAt: now + 540_000 }],
    // JOIN.md: a new phone asks to join.
    joins: [{ id: JOIN_ID, at: now - 30_000, expiresAt: now + 570_000, state: 'asks' }],
  };
}

export function stateOf(m: Inside): P.AccountState {
  const now = m.opts.now();
  if (!m.w.account) {
    m.w.account = m.opts.account === 'in' ? signedIn(m.w, now) : out('relay.example');
    lumenRelay(m, !!m.w.account.signedIn);
  }
  return m.w.account;
}

export async function handle(m: Inside, method: P.Method, p: Record<string, unknown>): Promise<unknown> {
  if (LOCAL.has(method) && m.opts.client) throw new EngineError('unauthorized', 'only the computer itself may do that');
  const s = stateOf(m);
  const now = m.opts.now();
  const set = (next: P.AccountState) => {
    const was = !!m.w.account?.signedIn;
    m.w.account = next;
    m.emit('account', { account: next });
    if (was !== !!next.signedIn) lumenRelay(m, !!next.signedIn);
    return next;
  };
  if (method === 'remote.lumenRelay' || method === 'remote.relay.new') {
    if (m.opts.client) throw new EngineError('unauthorized', 'local only');
    const r = m.w.remote;
    if (method === 'remote.lumenRelay') {
      r.lumenRelay = { ...(r.lumenRelay ?? { ready: 'yes' }), on: !!p.on };
      lumenRelay(m, !!s.signedIn);
    } else if (r.relay) {
      r.relay = { ...r.relay, hostId: Array.from({ length: 32 }, () => 'abcdefghijklmnopqrstuvwxyz234567'[Math.floor(Math.random() * 32)]).join('') };
      m.remoteChanged();
    }
    return r;
  }
  switch (method) {
    case 'account.get':
    case 'account.refresh':
      return s;
    case 'account.signin': {
      const service = typeof p.service === 'string' && p.service.trim() ? p.service.trim() : s.service;
      if (!service) throw new EngineError('bad-request', 'no account service');
      const end = ENDS[service];
      if (end === 'unreachable' || end === 'not-a-service') return set({ ...out(service), problem: end });
      if (end) {
        const asked = set({ ...out(service), signingIn: { userCode: 'WDJB-MJHT', verifyAt: 'https://github.com/login/device', expiresAt: now + 900_000 } });
        m.later(() => m.w.account === asked && set({ ...out(service), problem: end }), m.opts.still ? 300 : 1500);
        return asked;
      }
      const next = set({ ...out(service), signingIn: { userCode: 'WDJB-MJHT', verifyAt: 'https://github.com/login/device', expiresAt: now + 900_000 } });
      // As if the code were typed at GitHub a moment later.
      if (!m.opts.still) m.later(() => m.w.account === next && set({ ...signedIn(m.w, m.opts.now()), listed: false, asks: [], computers: signedIn(m.w, m.opts.now()).computers.slice(1) }), 1500);
      return next;
    }
    case 'account.signin.cancel':
      return set({ ...s, signingIn: undefined });
    case 'account.signout':
    case 'account.delete':
      return set(out(s.service));
    case 'account.list': {
      if (!s.signedIn) throw new EngineError('bad-request', 'not signed in');
      const listed = !!p.listed;
      const others = s.computers.filter((c) => !c.self);
      return set({ ...s, listed, computers: listed ? [selfCard(m.w, now), ...others] : others });
    }
    case 'account.ask': {
      const c = s.computers.find((x) => x.entryId === p.entryId && x.locked);
      if (!c) throw new EngineError('not-found', 'no such computer to ask');
      return set({ ...s, asking: { entryId: c.entryId, code: 'ACDE', expiresAt: now + 600_000 } });
    }
    case 'account.ask.cancel':
      return set({ ...s, asking: undefined });
    // JOIN.md: Approve… answers; the phone reveals a moment later (its name, and six digits on its screen); the
    // digits typed here are checked (once); a phone signs with its shell's key; then four digits to type there.
    case 'account.join.start':
    case 'account.join.approve':
    case 'account.join.signed':
    case 'account.join.refuse':
    case 'account.join.dismiss': {
      const joins = s.joins ?? [];
      const j = joins.find((x) => x.id === p.id);
      if (!j) throw new EngineError('not-found', 'no such request');
      const put = (next: P.AccountJoin | null) => set({ ...s, joins: next ? joins.map((x) => (x.id === j.id ? next : x)) : joins.filter((x) => x.id !== j.id) });
      if (method === 'account.join.refuse' || method === 'account.join.dismiss') return put(null);
      if (method === 'account.join.start') {
        if (j.state !== 'asks') throw new EngineError('conflict', 'another device of yours is answering this request');
        const waiting = put({ ...j, state: 'waiting' });
        const typing = () => {
          const cur = (m.w.account?.joins ?? []).find((x) => x.id === j.id);
          if (cur?.state === 'waiting') set({ ...m.w.account!, joins: (m.w.account!.joins ?? []).map((x) => (x.id === j.id ? { ...x, state: 'typing' as const, name: 'Pixel 9', os: 'android' as const } : x)) });
        };
        if (m.opts.still) typing();
        else m.later(typing, 700);
        return m.w.account ?? waiting;
      }
      if (method === 'account.join.approve') {
        if (j.state !== 'typing') throw new EngineError('conflict', 'that request is not waiting for its digits');
        if (String(p.digits) !== MOCK_SIX) return put({ ...j, state: 'ended', why: 'digits' });
        if (m.opts.client) {
          const sign: P.Statement = { v: 1, set: 'mock-set', kind: 'add', member: { id: 's-new-phone', kind: 'device', name: j.name ?? 'Pixel 9', os: 'android', key: 'k', tokenHash: 'h' }, by: 's-this-phone', at: now };
          return put({ ...j, state: 'signing', sign });
        }
        return put({ ...j, state: 'confirm', confirm: MOCK_FOUR });
      }
      if (j.state !== 'signing' || typeof p.sig !== 'string') throw new EngineError('conflict', 'that request is not waiting for a signature');
      return put({ ...j, state: 'confirm', confirm: MOCK_FOUR, sign: undefined });
    }
    case 'account.answer': {
      if (!s.asks.some((a) => a.id === p.id)) throw new EngineError('not-found', 'no such request');
      if (p.show) m.doRemote('remote.pair.start', {});
      return set({ ...s, asks: s.asks.filter((a) => a.id !== p.id) });
    }
  }
  throw new EngineError('bad-request', method);
}
