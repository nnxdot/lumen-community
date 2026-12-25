// Push in the MockEngine (docs/PUSH.md): which devices get pushes, for the Devices screen and the phone's
// Notifications. Loaded the first time a push method is called. In the demo the Fold gets pushes; the relay comes and
// goes with the demo's own relay setting.
import type * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { World } from './world';

interface Inside {
  w: World;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  opts: { client: boolean };
}

const regs = new WeakMap<object, P.PushDevice[]>();
const THIS_PHONE = 'd-pixel';

function list(m: Inside): P.PushDevice[] {
  let r = regs.get(m);
  if (!r) {
    const fold = m.w.remote.devices.find((d) => d.id === 'd-fold');
    r = fold ? [{ deviceId: fold.id, service: 'fcm', since: fold.pairedAt, lastAt: fold.lastSeenAt }] : [];
    regs.set(m, r);
  }
  return r;
}

function state(m: Inside): P.PushState {
  const relay = !!m.w.remote.relay;
  const paired = new Set(m.w.remote.devices.map((d) => d.id));
  return { relay, devices: list(m).filter((d) => paired.has(d.deviceId)), ...(relay ? {} : { problem: 'no-relay' as const }) };
}

function mine(m: Inside): P.PushMine {
  const s = state(m);
  return { registered: s.devices.some((d) => d.deviceId === THIS_PHONE), relay: s.relay, ...(s.problem ? { problem: s.problem } : {}) };
}

export function handle(m: Inside, method: string, p: Record<string, unknown>): unknown {
  switch (method) {
    case 'push.get':
      return mine(m);
    case 'push.devices':
      if (m.opts.client) throw new EngineError('unauthorized', 'local only');
      return state(m);
    case 'push.register':
    case 'push.unregister': {
      if (!m.opts.client) throw new EngineError('bad-request', 'only a paired device registers for push');
      const r = list(m).filter((d) => d.deviceId !== THIS_PHONE);
      if (method === 'push.register') r.push({ deviceId: THIS_PHONE, service: (p.service as P.PushService) ?? 'fcm', since: Date.now() });
      regs.set(m, r);
      return mine(m);
    }
  }
  throw new EngineError('bad-request', method);
}
