// R22: which computer of the set Settings → Agents shows. The pieces it is built from (an agent's keys, its
// environment, Add) read it from here and send their calls there; with nothing set they are this computer's, as before.
import { getContext, setContext } from 'svelte';
import type * as P from '../protocol/types';
import type { App } from '../state/app.svelte';
import { jobKey } from '../state/agent-jobs.svelte';
import { callOn, onId } from './store.svelte';

export interface On {
  /** Another computer's machine id; undefined for the computer this app talks to. */
  machineId?: string;
  name: string;
  agents: () => P.Agent[];
  /** It can't be reached: its list as it last said, nothing can be changed. */
  readOnly: () => boolean;
  call<M extends P.Method>(method: M, params: P.Params<M>): Promise<P.Reply<M>>;
  key(agentId: string): string;
}

const KEY = Symbol('agents-on');

export function makeOn(app: App, machineId: string | undefined, name: string, agents: () => P.Agent[], readOnly: () => boolean = () => false): On {
  const id = onId(app, machineId);
  return {
    machineId: id,
    name,
    agents,
    readOnly,
    call: (method, params) => callOn(app, id, method, params),
    key: (agentId) => jobKey(id, agentId),
  };
}

export function setOn(on: On) {
  setContext(KEY, on);
}

/** The computer shown, or this one. */
export function useOn(app: App): On {
  return (getContext(KEY) as On | undefined) ?? makeOn(app, undefined, app.machines.find((m) => m.self)?.name ?? app.machineName, () => app.agents);
}
