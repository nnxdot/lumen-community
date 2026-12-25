// Round 26, lane boat: the stand-in for the built-in add-on boat (lumen-proto/src/boat.rs). Never runs boat and never
// reaches boat.dev: made-up sandboxes as `boat list --json` would give them. `?boat=` picks a scene, and adds to the
// data set a thread whose agent works in a sandbox (its steps marked, its card under the step that started it):
//   running (two running, one stopped), stopped (all stopped), none (boat found, no sandboxes), many (long names,
//   fourteen sandboxes), off (the add-on off), missing (boat not on the computer). Without `?boat=` the add-on is off.
import type * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { BoatSandbox, BoatState } from '../../protocol/types-boat';
import { BOAT_ADDON_ID, BOAT_SAY_PART } from '../../protocol/types-boat';
import { blankShell, type MockThread, type World } from './world';

const M = 60_000,
  H = 60 * M,
  D = 24 * H;
type BoatWorld = World & { boat?: BoatState };
interface Inside {
  w: BoatWorld;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
}

const off = (found: boolean): BoatState => ({ on: false, found, sandboxes: [], threads: {}, steps: {}, opens: {} });

/** The scene's thread: Claude Code runs the import in a sandbox it made. */
function importThread(w: World, now: number, long: boolean): MockThread {
  const at = (ago: number) => now - ago;
  const id = 't-boat';
  const name = long ? 'import-test-against-a-clean-copy-of-the-production-database' : 'import-test';
  return {
    shell: blankShell(
      id,
      {
        agentId: 'claude',
        model: 'claude-opus-5-5',
        machineId: w.machineId,
        projectId: w.projects[0]?.id,
        title: long ? 'Run the whole import against a clean database in a sandbox, and keep the one on this computer untouched' : 'Run the import against a clean database',
        run: 'working',
        attention: { kind: 'working', at: at(41_000), startedAt: at(41_000) },
        updatedAt: at(41_000),
      },
      at(13 * M),
    ),
    entries: [
      { type: 'user', id: 'u-boat-1', at: at(13 * M), text: 'Run the import against a clean database, not mine.' },
      {
        type: 'agent',
        id: 'a-boat-1',
        at: at(13 * M),
        agentId: 'claude',
        model: 'claude-opus-5-5',
        state: 'working',
        text: "I'll run the import in a sandbox so your database is not touched.",
        steps: [
          { id: 's-boat-1', kind: 'run', state: 'ok', startedAt: at(12 * M), ms: 31_000, command: `boat new --type default --name ${name}`, exitCode: 0 },
          { id: 's-boat-2', kind: 'run', state: 'ok', startedAt: at(11 * M), ms: 8_000, command: `boat exec ${name} -- docker compose up -d db`, exitCode: 0 },
          { id: 's-boat-3', kind: 'run', state: 'running', startedAt: at(41_000), command: `boat exec ${name} -- npm run import -- --all`, output: ['Imported 41,200 of 96,000 rows'] },
        ],
      },
    ],
    pending: [],
    queue: [],
    files: [],
    allowed: new Set(),
  };
}

function sandboxes(scene: string, now: number, name: string): BoatSandbox[] {
  const run = (id: string, n: string, ago: number, extra: Partial<BoatSandbox> = {}): BoatSandbox => ({ id, name: n, state: 'running', running: true, size: 'default', vcpu: 4, memoryGb: 8, since: now - ago, createdAt: now - ago, stopsAt: now - ago + H, desktop: true, ...extra });
  const stop = (id: string, n: string, ago: number, extra: Partial<BoatSandbox> = {}): BoatSandbox => ({ id, name: n, state: 'archived', running: false, size: 'small', vcpu: 2, memoryGb: 4, createdAt: now - ago - 2 * H, stoppedAt: now - ago, keptUntil: now - ago + 14 * D, ...extra });
  const imp = run('bx_23456789', name, 12 * M, { dollars: 0.01, threads: ['t-boat'], stopsAt: now + 48 * M });
  if (scene === 'none') return [];
  if (scene === 'history') {
    return Array.from({ length: 39 }, (_, i) => {
      const suffix = ['coord', 'addons-join', 'fixb', 'cloud', 'live', 'makeit', 'effort', 'join'][i % 8];
      return stop('bx_23' + String(i + 222222), `lumen-next-r${18 - Math.floor(i / 8)}-${suffix}`, 10 * D + i * H, {
        keptUntil: undefined, dollars: (3 + i) / 100, size: ['small', 'default', 'large'][i % 3],
        vcpu: 2 << (i % 3), memoryGb: 4 << (i % 3),
      });
    });
  }
  if (scene === 'stopped') return [stop('bx_23456789', name, 20 * M, { threads: ['t-boat'] }), stop('bx_3456789a', 'demo-build', 5 * H), stop('bx_456789ab', 'musicplayer-ci', 26 * H)];
  const base = [imp, run('bx_3456789a', 'demo-build', 3 * H + 5 * M, { dollars: 0.11, stopsAt: now + 55 * M, desktop: false }), stop('bx_456789ab', 'musicplayer-ci', 26 * H)];
  if (scene !== 'many') return base;
  const more: BoatSandbox[] = [];
  for (let i = 0; i < 11; i++) {
    const id = `bx_5${'abcdefghjkm'[i]}${'23456789'.slice(0, 6)}`;
    more.push(i % 3 === 2 ? stop(id, `nightly-e2e-${i}-on-every-browser-and-every-screen-size`, (i + 2) * D) : run(id, `pr-${4120 + i}-review-app`, (i + 1) * 17 * M, { dollars: 0.02 * (i + 1), stopsAt: i % 4 === 0 ? undefined : now + (i + 1) * 9 * M, size: i % 2 ? 'large' : 'small', vcpu: i % 2 ? 8 : 2, memoryGb: i % 2 ? 16 : 4 }));
  }
  return [...base, ...more];
}

/** The data set with a scene's thread and its boat state (load.ts, `?boat=`). */
export function boatWorld(w: World, scene: string, now = Date.now()): void {
  const bw = w as BoatWorld;
  if (scene === 'missing') return void (bw.boat = off(false));
  const long = scene === 'many';
  const t = importThread(w, now, long);
  w.threads.unshift(t);
  const name = (t.entries[1] as P.AgentEntry).steps![0].command!.split('--name ')[1];
  const list = sandboxes(scene, now, name);
  bw.boat = {
    on: scene !== 'off',
    found: true,
    readAt: now - 20_000,
    sandboxes: list,
    threads: scene === 'none' ? {} : { 't-boat': 'bx_23456789' },
    steps: scene === 'none' ? {} : { 't-boat': { 's-boat-2': 'bx_23456789', 's-boat-3': 'bx_23456789' } },
    opens: scene === 'none' ? {} : { 't-boat': { 's-boat-1': 'bx_23456789' } },
    plan: { hours: 555.56, remaining: 441.12, resetsAt: now + 9 * D },
    walletDollars: 52.4,
    month: { used: 4.12, of: 20, resetsAt: now + 9 * D },
  };
}

/** `addon.boat…`, as the engine answers them. */
export function handle(m: Inside, method: string, p: Record<string, unknown>): unknown {
  const s = (m.w.boat ??= off(false));
  if (method === 'addon.boat') return { ...s, device: undefined };
  if (method === 'addon.boat.refresh') return {};
  const sb = s.sandboxes.find((x) => x.id === p.id || x.name === p.id);
  if (!s.on) throw new EngineError('conflict', 'The boat add-on is off. Turn it on in Settings, Add-ons.');
  if (!sb) throw new EngineError('not-found', `boat has no sandbox ${String(p.id)}`);
  if (method === 'addon.boat.activity') {
    const t = m.w.threads.find((t) => t.shell.id === p.threadId);
    if (!t || !sb.running || s.threads[t.shell.id] !== sb.id) return {};
    const e = t.entries.findLast((e) => e.type === 'agent' && e.state === 'working');
    if (e?.type !== 'agent') return {};
    const step = e.steps.findLast((step) => step.state === 'running' && s.steps[t.shell.id]?.[step.id] === sb.id);
    return step ? { command: step.command, line: step.output?.at(-1) } : {};
  }
  if (method === 'addon.boat.desktop') {
    if (!sb.running) throw new EngineError('conflict', `${sb.name} is stopped; its desktop opens while it runs.`);
    return {};
  }
  if (method === 'addon.boat.stop') {
    const now = Date.now();
    m.w.boat = { ...s, sandboxes: s.sandboxes.map((x) => (x.id === sb.id ? { ...x, state: 'archived', running: false, since: undefined, stopsAt: undefined, stoppedAt: now, keptUntil: now + 14 * D } : x)) };
    setTimeout(() => m.emit('addon.say', { addonId: BOAT_ADDON_ID, partId: BOAT_SAY_PART, data: m.w.boat }), 0);
    return {};
  }
  throw new EngineError('bad-request', `no method ${method}`);
}
