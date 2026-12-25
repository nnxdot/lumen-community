// r27-steer (Sam's 92: "the demo agent is still there as a provider"): round 26 took the Demo agent out of the app's
// own engine (`--demo-agent` does nothing now), yet a list can still carry it: another computer of hers running an
// engine from before, or an engine started with LUMEN_NEXT_FAKE=1 left in the computer's environment. The real app
// never lists it, on any platform. The mock engine, the checkers' engine in a browser (`fake-agent`) and the phone's
// Try the demo keep it.
import type { Agent } from '../protocol/types';

declare const __LUMEN_TAURI__: boolean;
const TAURI_BUILD = typeof __LUMEN_TAURI__ !== 'undefined' && __LUMEN_TAURI__;

/** The Demo agent and its other instances (`fake`, `fake~…`). */
export function isDemoAgent(id: string | undefined): boolean {
  return !!id && (id === 'fake' || id.startsWith('fake~'));
}

/** Whether this app shows the Demo agent: the phone's Try the demo, the mock engine, or the checkers' engine in a
 *  browser (never the app's own build). */
export function keepsDemo(o: { demo?: boolean; has?: (f: string) => boolean }, tauri = TAURI_BUILD): boolean {
  const has = (f: string) => !!o.has?.(f);
  return !!o.demo || has('mock') || (!tauri && has('fake-agent'));
}

/** A list of agents as this app offers it. */
export function realAgents(list: Agent[], keep: boolean): Agent[] {
  return keep || !list.some((a) => isDemoAgent(a.id)) ? list : list.filter((a) => !isDemoAgent(a.id));
}
