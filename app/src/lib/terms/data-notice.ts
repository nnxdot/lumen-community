// r17-terms: the data notice before an agent's first run on a computer. Shown once per agent and computer: kept in
// this device's storage by the computer's id and the agent's base, and not shown at all where a thread of that agent
// is already on that computer (it has run there). Loaded only when a thread is made.
import { mount, unmount } from 'svelte';
import type * as P from '../protocol/types';
import { companyOf } from './words-terms';

interface Asker {
  info: P.EngineInfo | null;
  shells: Map<string, P.ThreadShell>;
  agentName(id: string | undefined): string;
}

const base = (id: string) => id.split('~')[0];

/** Whether to go on: true when no note is due, or she said Send. */
export async function dataNotice(app: Asker, agentId: string, machineId?: string): Promise<boolean> {
  const company = companyOf(agentId);
  if (!company || typeof document === 'undefined') return true;
  // The stand-in engine (checkers, the browser demo) shows it only when asked (`?datanotice=1`).
  if (app.info?.features.includes('mock') && !new URLSearchParams(location.search).has('datanotice')) return true;
  const mid = machineId ?? app.info?.machineId ?? '';
  const key = `lumen-data-notice:${mid}:${base(agentId)}`;
  try {
    if (localStorage.getItem(key)) return true;
  } catch {
    /* no storage: ask, as on a first run */
  }
  for (const s of app.shells.values()) if (s.machineId === mid && base(s.agentId) === base(agentId)) return true;
  const DataNotice = (await import('./DataNotice.svelte')).default;
  const go = await new Promise<boolean>((resolve) => {
    const target = document.body;
    let c: ReturnType<typeof mount> | null = null;
    c = mount(DataNotice, {
      target,
      props: {
        agent: app.agentName(agentId),
        company,
        onDone: (v: boolean) => {
          resolve(v);
          queueMicrotask(() => c && void unmount(c));
        },
      },
    });
  });
  if (go) {
    try {
      localStorage.setItem(key, String(Date.now()));
    } catch {
      /* kept for this run only */
    }
  }
  return go;
}
