// Round 28, lane health (item 120): `?far=off`, the stand-in answering as the engine does for another computer of the
// set that can't be reached (SET.md "One door"; crates/lumen-engine/src/set/door.rs `target` and `cannot_reach`): a
// call that names a thread or a project on that computer, or its machineId, is refused with the engine's own words,
// "<name> can't be reached now (<why>). Nothing was sent to it; try again when it is back." `set.machine` still
// answers with its agents as it last said them (mock/agents-r22.ts), and `thread.close` is told, never refused. Each
// refusal is noted on `window.__lumenFarOff` with the call and where it was asked from, for r28health.mjs.
import { EngineError } from '../../protocol/types';
import type { World } from './world';

/** The engine's methods that are never passed on to another computer (door.rs `never`). */
const NEVER = /^(hello|sync|pair|search\.threads|inbox\.day|usage\.refresh|attachment\.fromPath|reach\.|test\.clock|remote\.|device\.|prompts\.|alerts\.|account\.|push\.|cloud\.|theme\.|pet\.|addon)/;
const KEYS = ['threadId', 'projectId', 'id', 'forwardId', 'socketId'] as const;
/** Why it can't be reached, in the engine's words for her case (every route tried, none answered). */
export const FAR_WHY = 'nothing answers at 192.168.1.31:47611; the relay: the computer is not connected to the relay; no answer in time';

type Inside = { w: World; threads: Map<string, { shell: { machineId?: string } }> };
export type FarRefusal = { method: string; params: unknown; at: number; from: string };

/** The offline computer (not this one) a call concerns, as the engine's `target` finds it, or undefined. */
export function farTarget(m: Inside, method: string, p: Record<string, unknown>) {
  if (NEVER.test(method) || method === 'thread.close' || method === 'set.machine') return undefined;
  if (method.startsWith('set.') && method !== 'set.folders') return undefined;
  const off = (id: unknown) => m.w.machines.find((x) => x.id === id && !x.self && !x.online);
  if (typeof p.machineId === 'string') return off(p.machineId);
  for (const k of KEYS) {
    const v = p[k];
    if (typeof v !== 'string') continue;
    const t = m.threads.get(v);
    if (t) return off(t.shell.machineId);
    const pr = m.w.projects.find((x) => x.id === v);
    if (pr) return off(pr.machineId);
  }
  return undefined;
}

export const farWords = (name: string) => `${name} can't be reached now (${FAR_WHY}). Nothing was sent to it; try again when it is back.`;

/** Puts the refusal in front of the stand-in's requests. The offline computer keeps a project of its own, with an
 *  icon, and its thread is in it (as her MacBook Air's projects are listed on her Mac). */
export function farOff(mock: object) {
  const m = mock as unknown as Inside & { request: (method: string, params: unknown) => Promise<unknown> };
  const off = m.w.machines.find((x) => !x.self && !x.online);
  if (off && !m.w.projects.some((p) => p.id === 'p-far')) {
    m.w.projects.push({ id: 'p-far', name: 'tray', path: 'C:\\Users\\dev\\Developer\\tray', machineId: off.id, color: '#8a6bd1', order: 9, isGit: true, branch: 'main', working: 0, icon: { v: 'f1', from: 'found', name: 'icon.svg' } } as World['projects'][number]);
    for (const t of m.threads.values()) if (t.shell.machineId === off.id) (t.shell as { projectId?: string }).projectId = 'p-far';
  }
  const ask = m.request.bind(m);
  const log: FarRefusal[] = [];
  if (typeof window !== 'undefined') (window as unknown as { __lumenFarOff?: FarRefusal[] }).__lumenFarOff = log;
  m.request = (method, params) => {
    const there = farTarget(m, method, (params ?? {}) as Record<string, unknown>);
    if (!there) return ask(method, params);
    log.push({ method, params, at: Date.now(), from: String(new Error().stack ?? '').split('\n').slice(2, 8).join('\n') });
    return Promise.reject(new EngineError('unavailable', farWords(there.name)));
  };
}
