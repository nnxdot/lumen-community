// Updates in the MockEngine (docs/UPDATES.md): update.get, set, check, apply, seen, report and download, as the
// engine answers them. Loaded the first time one is called. The state starts from `?update=` in the page's address
// (none, ready, staged, changed, back, failed, off, engine; round 25: downloading, installing, broke), so the checks and the pictures can show each.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { World } from './world';

interface Inside {
  w: World;
  opts: { client: boolean; speed: number; guest?: boolean };
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  later(fn: () => void, ms: number): unknown;
}

const NOTES = 'Lumen updates itself now: on a computer it waits for you to restart, and never under a working turn.\nThe composer keeps a draft for each thread.\nSettings, About shows what changed after an update.';
const NEXT: P.UpdateOffer = { version: '0.1.0', build: 8, notes: NOTES, size: 91_234_567 };

function start(): P.UpdateState {
  const q = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('update') : null;
  const at = Date.now() - 2 * 3_600_000;
  const base: P.UpdateState = { channel: 'stable', setUp: true, carrier: 'app', version: '0.1.0', build: 7, auto: true, first: false, phase: 'idle', checkedAt: at };
  switch (q) {
    case 'ready':
      return { ...base, phase: 'ready', offer: NEXT };
    case 'staged':
      return { ...base, stagedShare: 10 };
    case 'changed':
      return { ...base, build: 8, changed: { fromBuild: 7, version: '0.1.0', build: 8, notes: NOTES } };
    case 'back':
      return { ...base, wentBack: { from: 8, to: 7, at: Date.now() - 600_000 } };
    case 'failed':
      return { ...base, phase: 'idle', error: 'Could not look for updates: the update server could not be reached (connection refused).' };
    case 'off':
      return { ...base, setUp: false, build: 0, checkedAt: undefined };
    case 'engine':
      return { ...base, carrier: 'engine', phase: 'ready', offer: NEXT };
    // Round 25 (lane fix, item 3): an update under way and one that failed, for the progress's checks and pictures.
    case 'downloading':
      return { ...base, phase: 'downloading', offer: NEXT };
    case 'installing':
      return { ...base, carrier: 'engine', phase: 'installing', offer: NEXT };
    case 'broke':
      return { ...base, phase: 'failed', offer: NEXT, error: 'the download failed or its signature is wrong (connection reset)' };
    default:
      return base;
  }
}

function state(w: World): P.UpdateState {
  const x = w as World & { updates?: P.UpdateState };
  return (x.updates ??= start());
}

function put(m: Inside, s: P.UpdateState) {
  (m.w as World & { updates?: P.UpdateState }).updates = s;
  m.emit('update', { update: s });
  return s;
}

const localOnly = (m: Inside) => {
  if (m.opts.client) throw new EngineError('unauthorized', 'only the computer itself may do that');
};

export function handle(m: Inside, method: P.Method, p: Record<string, unknown>): unknown {
  const s = state(m.w);
  const t = (ms: number) => ms * (m.opts.speed || 1);
  switch (method) {
    case 'update.get':
      return s;
    case 'update.set': {
      // A member phone can ask its paired desktop to restart. Preferences remain local in this demo.
      if (m.opts.client && !m.opts.guest && p.restart === true && Object.keys(p).length === 1 && s.carrier === 'app') {
        if (!s.offer) throw new EngineError('not-found', 'no update to install');
        const offer = s.offer;
        m.later(() => put(m, { ...s, build: offer.build, offer: undefined, phase: 'idle' }), t(700));
        return put(m, { ...s, restartAsked: Date.now(), phase: 'installing', error: undefined });
      }
      localOnly(m);
      const q = p as P.Params<'update.set'>;
      if (q.channel !== undefined && q.channel !== 'stable' && q.channel !== 'beta') throw new EngineError('bad-request', 'Unknown release channel.');
      if (q.channel && q.channel !== s.channel) {
        if (['checking', 'downloading', 'installing'].includes(s.phase)) throw new EngineError('conflict', 'Wait for the update to finish.');
        return put(m, { ...s, channel: q.channel, offer: undefined, phase: 'idle', restartAsked: undefined, checkedAt: undefined, stagedShare: undefined, error: undefined });
      }
      return put(m, { ...s, ...(q.auto !== undefined ? { auto: q.auto } : {}), ...(q.first !== undefined ? { first: q.first } : {}) });
    }
    case 'update.check': {
      if (m.opts.guest) throw new EngineError('unauthorized', 'Only a member may request an update check.');
      if (!s.setUp) throw new EngineError('unavailable', 'Updates are not set up in this build');
      const now = put(m, { ...s, phase: s.phase === 'ready' ? 'ready' : 'checking', error: undefined });
      m.later(() => {
        const cur = state(m.w);
        const candidate = cur.channel === 'beta' ? { ...NEXT, build: 9, notes: 'Preview the latest changes on this device.' } : NEXT;
        if (cur.build >= candidate.build) return void put(m, { ...cur, phase: 'idle', checkedAt: Date.now() });
        const found: P.UpdateState = { ...cur, offer: candidate, checkedAt: Date.now(), phase: cur.phase === 'ready' ? 'ready' : 'idle' };
        put(m, found);
        // The app downloads by itself when "Update Lumen by itself" is on.
        if (found.auto && found.phase === 'idle') {
          m.later(() => {
            if (state(m.w).offer?.build === candidate.build) put(m, { ...state(m.w), phase: 'downloading' });
          }, t(150));
          m.later(() => {
            if (state(m.w).offer?.build === candidate.build) put(m, { ...state(m.w), phase: 'ready' });
          }, t(900));
        }
      }, t(500));
      return now;
    }
    case 'update.apply': {
      if (s.carrier !== 'engine' || m.opts.guest) localOnly(m);
      if (!s.offer) throw new EngineError('not-found', 'no update to install');
      const offer = s.offer;
      // As a restart would: the new build starts and says what changed.
      m.later(() => put(m, { ...state(m.w), build: offer.build, offer: undefined, phase: 'idle', changed: { fromBuild: s.build, version: offer.version, build: offer.build, notes: offer.notes } }), t(700));
      return put(m, { ...s, phase: 'installing' });
    }
    case 'update.seen':
      localOnly(m);
      return put(m, { ...s, changed: undefined, wentBack: undefined });
    case 'update.report': {
      localOnly(m);
      const q = p as P.Params<'update.report'>;
      if (s.offer?.build !== q.build) throw new EngineError('not-found', 'not the update this engine chose');
      return put(m, { ...s, phase: q.phase, error: q.error });
    }
    case 'update.download': {
      localOnly(m);
      if (!s.offer) throw new EngineError('not-found', 'no update chosen');
      return { version: s.offer.version, build: s.offer.build, notes: s.offer.notes, url: 'https://updates.example/app/8/Lumen-Next.AppImage', sha256: '0'.repeat(64), size: s.offer.size, signature: '', format: String(p.format ?? 'appimage') };
    }
  }
  throw new EngineError('bad-request', method);
}
