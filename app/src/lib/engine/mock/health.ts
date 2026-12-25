// Health in the MockEngine (docs/HEALTH.md): Check Lumen and Repair, Repair by itself and Done by itself, the
// diagnostics file, crash records, backups with Restore and Reset, the command on PATH and a restart, as the engine
// answers them. Loaded the first time one is called; nothing runs between calls. `?health=` in the page's address sets
// how they go, for the checks and the pictures: `bad` (things to look at), `fixfail` (Repair leaves some), `crash`
// (two crash records), `none` (never looked, no backup), `many` (worst-case lists and words), `onpath` (lumen works in
// a terminal already), `slow` (a check takes a second and a half), `recovered` (round 16: what the engine set right by
// itself), `unreadable` (health.get fails); several at once with commas.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { World } from './world';

interface Inside {
  w: World;
  opts: { client: boolean; speed: number; now: () => number };
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  reconnect(): void;
}

const flags = () => (typeof location !== 'undefined' ? (new URLSearchParams(location.search).get('health') ?? '').split(',') : []);
const has = (f: string) => flags().includes(f);

type Kept = { st: P.HealthState; fixed: boolean; restarts: number };
type Inner = World & { health?: Kept };

const H = 3_600_000;
const D = 24 * H;

function machine(m: Inside) {
  return m.w.machines.find((x) => x.self)?.name ?? 'this computer';
}
function os(m: Inside) {
  return m.w.machines.find((x) => x.self)?.os ?? 'mac';
}

function backups(now: number): P.BackupInfo[] {
  const b = (at: number, why: P.BackupInfo['why'], p: number, t: number, mb: number, i = 0): P.BackupInfo => {
    const d = new Date(at);
    const s = `${d.getUTCFullYear()}-${String(d.getUTCMonth() + 1).padStart(2, '0')}-${String(d.getUTCDate()).padStart(2, '0')}-${String(d.getUTCHours()).padStart(2, '0')}${String(d.getUTCMinutes()).padStart(2, '0')}`;
    const suf = { auto: '-daily', hand: '', beforeRestore: '-before-restore', beforeReset: '-before-reset', kept: '-kept' }[why];
    return { id: `lumen-${s}${suf}${i ? `-${i}` : ''}.lumenbackup`, at, bytes: Math.round(mb * 1048576), why, counts: { projects: p, threads: t, messages: t * 38 }, version: '0.1.0' };
  };
  if (has('none')) return [];
  // Round 23 (lane health): as the engine keeps them, a daily one each day of the last week but one (the computer was
  // off), one by hand, and one a week before that, so the backups' last 14 days read as they would.
  const list = [b(now - 9 * H, 'auto', 4, 31, 4.6), b(now - 33 * H, 'auto', 4, 29, 4.4), b(now - 2 * D - 9 * H, 'auto', 4, 28, 4.3), b(now - 3 * D - 5 * H, 'hand', 3, 27, 4.1), b(now - 4 * D - 9 * H, 'auto', 3, 26, 4.0), b(now - 6 * D - 9 * H, 'auto', 3, 24, 3.8), b(now - 10 * D - 9 * H, 'auto', 3, 22, 3.5)];
  if (has('many')) for (let i = 1; i <= 14; i++) list.push(b(now - (6 + i) * D, i % 4 === 0 ? 'beforeRestore' : 'auto', 3, 24 - i, 3.6, i));
  return list;
}

function checks(m: Inside, kind: P.HealthRun['kind'], k: Kept): P.HealthCheck[] {
  const bad = has('bad') || has('many') || has('fixfail');
  const repaired = kind !== 'look' || k.fixed;
  const fail = has('fixfail');
  const long = has('many');
  const ch = (id: string, title: string, level: P.HealthLevel, words: string, extra: Partial<P.HealthCheck> = {}): P.HealthCheck => ({ id, title, level, words, ...extra });
  const out: P.HealthCheck[] = [ch('engine', 'The engine', 'ok', '0.1.0 (build 214) answers, running for 3 h 2 min.'), ch('disk', 'Disk space', has('many') ? 'warn' : 'ok', has('many') ? '1.4 GB free. Lumen wants at least 2 GB to work well.' : '72.4 GB free.')];
  if (bad && os(m) !== 'windows') {
    out.push(
      !repaired
        ? ch('folder', "Lumen's folder", 'warn', "Other users of this computer can look inside Lumen's data folder.", { fix: "Make it this user's alone." })
        : kind === 'look'
          ? ch('folder', "Lumen's folder", 'ok', "Lumen can read and write it, and it is this user's alone.")
          : ch('folder', "Lumen's folder", 'fixed', "It is this user's alone again."),
    );
  } else out.push(ch('folder', "Lumen's folder", 'ok', "Lumen can read and write it, and it is this user's alone."));
  out.push(ch('database', 'Threads and projects', 'ok', "Saved whole: SQLite's own check finds nothing wrong."));
  if (bad) {
    const name = long ? 'set-cache.json, account.json, acp-agents.json, agent-paths.json' : 'set-cache.json';
    out.push(
      !repaired
        ? ch('files', "Lumen's own files", 'fail', `${long ? '4 files' : '1 file'} can't be read: ${name}.`, { fix: 'Set the damaged cache aside; Lumen makes it again.' })
        : kind === 'look'
          ? ch('files', "Lumen's own files", fail ? 'fail' : 'ok', fail ? '3 files can\'t be read: account.json, acp-agents.json, agent-paths.json.' : 'Each of them reads.')
          : fail
            ? ch('files', "Lumen's own files", 'couldnt', 'Left as they are, so nothing in them is lost: account.json, acp-agents.json, agent-paths.json.')
            : ch('files', "Lumen's own files", 'fixed', 'Set aside set-cache.json, which Lumen makes again.'),
    );
    out.push(!repaired ? ch('leftovers', 'Leftover files', 'warn', '3 leftover files from earlier runs.', { fix: 'Take them out.' }) : kind === 'look' ? ch('leftovers', 'Leftover files', 'ok', 'None.') : ch('leftovers', 'Leftover files', 'fixed', 'Took out 3 leftover files.'));
  } else {
    out.push(ch('files', "Lumen's own files", 'ok', 'Each of them reads.'), ch('leftovers', 'Leftover files', 'ok', 'None.'));
  }
  out.push(ch('logs', 'Logs', 'ok', '1.2 MB in all.'));
  const st = k.st;
  const last = st.backups[0]?.at;
  out.push(
    !last ? ch('backups', 'Backups', 'warn', 'There is no backup yet.', { fix: 'Make one now.', go: 'health' }) : ch('backups', 'Backups', 'ok', `The last was made ${Math.round((m.opts.now() - last) / H)} hours ago.`),
  );
  out.push(st.crashes.length ? ch('crashes', 'Crashes', 'warn', `The engine stopped on an error ${st.crashes.length === 1 ? 'once' : st.crashes.length === 2 ? 'twice' : `${st.crashes.length} times`} this week. Its records can go in a report.`, { go: 'health' }) : ch('crashes', 'Crashes', 'ok', 'None this week.'));
  const out1 = m.w.agents.filter((a) => a.installed && a.problem === 'not-signed-in' && !a.bot).map((a) => a.name);
  if (bad && !out1.length) out1.push('Cursor');
  const ready = m.w.agents.filter((a) => a.installed && !a.bot).length - out1.length;
  out.push(
    out1.length
      ? kind === 'repair'
        ? ch('agents', 'Agents', 'couldnt', `Looked again, and still: ${ready} agents ready; ${out1.join(', ')} signed out. Sign in or update them in Settings, Agents.`)
        : ch('agents', 'Agents', 'warn', `${ready} agents ready; ${out1.join(', ')} signed out.`, { fix: 'Look for them again.', go: 'agents' })
      : ch('agents', 'Agents', 'ok', `${ready} agents ready.`),
  );
  const r = m.w.remote;
  out.push(
    r.enabled
      ? ch('reach', 'Other devices', has('bad') ? 'warn' : 'ok', `${r.devices.length} devices paired${has('bad') ? "; the relay can't be reached, Lumen tries again by itself" : ''}.`, has('bad') ? { go: 'devices' } : {})
      : ch('reach', 'Other devices', 'ok', 'This computer is not open to other devices.'),
  );
  out.push(st.cli?.onPath || has('onpath') ? ch('terminal', 'The lumen command', 'ok', 'Works in a new terminal.') : ch('terminal', 'The lumen command', 'ok', 'Not on PATH: Settings, Health puts it there when asked.', { go: 'health' }));
  return out;
}

function cli(m: Inside, on: boolean): P.CliState {
  if (os(m) === 'windows')
    return on
      ? { onPath: true, added: true, command: '~\\AppData\\Roaming\\LumenNext\\cli\\lumen.cmd' }
      : { onPath: false, added: false, command: '~\\AppData\\Roaming\\LumenNext\\cli\\lumen.cmd', note: 'Adds ~\\AppData\\Roaming\\LumenNext\\cli to your PATH.' };
  return on
    ? { onPath: true, added: true, command: '~/.local/bin/lumen', file: '~/.zshrc' }
    : {
        onPath: false,
        added: false,
        command: '~/.local/bin/lumen',
        file: '~/.zshrc',
        lines: '# Lumen Next: the lumen command (Settings, Health). `lumen path --remove` takes these lines out.\nexport PATH="$PATH:$HOME/.local/bin"\n# End of Lumen Next\'s lines',
      };
}

function kept(m: Inside): Kept {
  const w = m.w as Inner;
  if (w.health) return w.health;
  const now = m.opts.now();
  const did: P.DidEntry[] = has('none')
    ? []
    : [
        { id: 'did_1', at: now - 20 * H, check: 'leftovers', outcome: 'done', words: 'Leftover files: Took out 2 leftover files.' },
        { id: 'did_2', at: now - 4 * D, check: 'backups', outcome: 'done', words: 'Backups: Made a backup.' },
      ];
  if (has('many'))
    for (let i = 3; i <= 24; i++)
      did.push({
        id: `did_${i}`,
        at: now - i * D,
        check: i % 3 ? 'logs' : 'files',
        outcome: i % 5 ? 'done' : 'couldnt',
        words: i % 5 ? `Logs: Kept the last 1 MB of engine.log (${8 + i} MB), ui.log (9 MB) and an old log from a much earlier build of Lumen Next with a long name.` : "Lumen's own files: Left as they are, so nothing in them is lost: account.json. It has stopped trying; Repair tries again.",
      });
  // Round 16 (recover): what the engine set right on its own (`?health=recovered`, and in `many`).
  if (has('recovered') || has('many'))
    did.push(
      { id: 'did_r1', at: now - 3 * 60_000, check: 'recovered', outcome: 'done', words: "agent-env.json (the agents' environment values) couldn't be read: it doesn't read as Lumen's (damaged or half-written). It is kept as agent-env.json.damaged-2026-12-01-1432, and that part started empty." },
      { id: 'did_r2', at: now - 2 * H, check: 'recovered', outcome: 'done', words: "Lumen's engine stopped answering: its state was held for 60 s by src/agent_env.rs:212. It was started again by itself." },
      ...(has('many')
        ? [{ id: 'did_r3', at: now - 3 * D, check: 'recovered', outcome: 'done' as const, words: 'A request (agent.envSet) took over 10 s, so what came after it went on without waiting for it.' }]
        : []),
    );
  did.sort((a, b) => b.at - a.at);
  const crashes: P.CrashRecord[] = has('crash') || has('many')
    ? [
        { id: 'crash_1', at: now - 2 * H, words: 'called `Option::unwrap()` on a `None` value', place: 'src/run.rs:412', version: '0.1.0 (build 214)' },
        // Round 23 (lane health): the same crash three times is one row in Health.
        { id: 'crash_1b', at: now - 26 * H, words: 'called `Option::unwrap()` on a `None` value', place: 'src/run.rs:412', version: '0.1.0 (build 214)' },
        { id: 'crash_1c', at: now - 2 * D - 4 * H, words: 'called `Option::unwrap()` on a `None` value', place: 'src/run.rs:412', version: '0.1.0 (build 213)' },
        { id: 'crash_2', at: now - 3 * D, words: has('many') ? "a thread's store write failed: database is locked (code 5) while the checkpoint of ‹Lumen›/lumen-next.db-wal was running for longer than the engine waits" : 'index out of bounds: the len is 3 but the index is 3', place: 'src/checkpoint.rs:88', version: '0.1.0 (build 213)' },
      ]
    : [];
  const st: P.HealthState = { selfRepair: true, did, crashes, backups: backups(now), working: m.w.threads.filter((t) => t.shell.run === 'working').length, ...(has('none') ? {} : { lastLook: now - 20 * H }) };
  if (!m.opts.client) st.cli = cli(m, has('onpath'));
  w.health = { st, fixed: false, restarts: 0 };
  return w.health;
}

function report(m: Inside, p: P.Params<'health.report'>): P.HealthReport {
  const k = kept(m);
  const name = p.names ? machine(m) : 'this computer';
  const run = k.st.lastRun ?? { kind: 'look', at: m.opts.now(), checks: checks(m, 'look', k) };
  const lv: Record<string, string> = { ok: 'OK       ', warn: 'LOOK     ', fail: 'WRONG    ', fixed: 'FIXED    ', couldnt: 'NOT FIXED' };
  const when = (t: number) => new Date(t).toISOString().slice(0, 16).replace('T', ' ') + ' UTC';
  const lines = [
    'The engine',
    '  0.1.0 (build 214) (protocol 3)',
    `  ${os(m) === 'windows' ? 'Windows on x86_64' : 'macOS on aarch64'}, running for 3 h 2 min`,
    '  Features: ' + 'fake-agent, terminal, memory, alerts, push, account, preview, bots, set, updates, schedules, agent-setup, health',
    '',
    'The workspace',
    `  ${m.w.projects.length} projects, ${m.w.threads.length} threads (${k.st.working} working now), ${m.w.threads.length * 38} messages`,
    `  Open to other devices: ${m.w.remote.enabled ? 'yes' : 'no'}; ${m.w.remote.devices.length} paired, 0 connected now; relay: none`,
    '',
    'Agents',
    ...m.w.agents.filter((a) => !a.bot).map((a) => `  ${a.name}${a.version ? ` ${a.version}` : ''}: ${!a.installed ? 'not found' : a.problem === 'not-signed-in' ? 'signed out' : 'ready'}`),
    '',
    `Check Lumen, ${when(run.at)}`,
    ...run.checks.map((c) => `  ${lv[c.level]}  ${c.title}: ${c.words}`),
    '',
    'Done by itself',
    ...(k.st.did.length ? k.st.did.slice(0, 20).map((d) => `  ${when(d.at)}  ${d.words}`) : ['  Nothing yet.']),
    '',
    'Crash records',
    ...(k.st.crashes.length ? k.st.crashes.map((c) => `  ${when(c.at)}  ${c.words} (${c.version}, ${c.place})`) : ['  None.']),
    '',
    'Backups',
    k.st.backups.length ? `  ${k.st.backups.length} kept; the newest made ${when(k.st.backups[0].at)}` : '  None yet.',
  ];
  if (p.log) {
    lines.push('', "The engine's log, its last 200 lines");
    const path = p.paths ? '~/work/lumen-site' : '‹a path›';
    for (let i = 0; i < (has('many') ? 200 : 14); i++)
      lines.push(
        `  lumen-engine: ${
          [
            `listening on 127.0.0.1:47610 (‹Lumen›)`,
            `a run of ‹a thread› ended`,
            `opened ${path} on ${name}`,
            'relay: connected to https://relay.nnx.fyi/…',
            `store: wrote 3 entries`,
            'relay token=‹hidden› refreshed',
            `agents: Claude Code 2.1.40 found at ${p.paths ? '~/.local/bin/claude' : '‹a path›'}`,
          ][i % 7]
        }`,
      );
  }
  const d = new Date(m.opts.now());
  return { text: lines.join('\n'), name: `lumen-diagnostics-${d.toISOString().slice(0, 10)}.txt` };
}

async function wait(m: Inside, ms: number) {
  await new Promise((ok) => setTimeout(ok, ms * (m.opts.speed || 1)));
}

export async function handle(m: Inside, method: P.Method, p: Record<string, unknown>): Promise<unknown> {
  const k = kept(m);
  const st = k.st;
  const now = m.opts.now();
  const local = () => {
    if (m.opts.client) throw new EngineError('unauthorized', 'only the computer itself may do that');
  };
  switch (method) {
    case 'health.get':
      // Round 16 (recover): an engine that doesn't say how it is (`?health=unreadable`), for the pictures.
      if (has('unreadable')) throw new EngineError('unavailable', "Lumen's engine did not answer in 30 seconds. Try again.");
      st.working = m.w.threads.filter((t) => t.shell.run === 'working').length;
      return structuredClone(st);
    case 'health.check':
    case 'health.repair': {
      const kind = method === 'health.check' ? 'look' : 'repair';
      if (has('slow')) await wait(m, 1500);
      const run: P.HealthRun = { kind, at: m.opts.now(), checks: checks(m, kind, k) };
      if (kind === 'repair') k.fixed = true;
      st.lastRun = run;
      return structuredClone(run);
    }
    case 'health.set':
      st.selfRepair = !!p.selfRepair;
      return structuredClone(st);
    case 'health.report':
      if (has('slow')) await wait(m, 800);
      return report(m, p as P.Params<'health.report'>);
    case 'health.clearCrashes':
      st.crashes = [];
      return structuredClone(st);
    case 'backup.make': {
      const d = new Date(now);
      const s = `${d.getUTCFullYear()}-${String(d.getUTCMonth() + 1).padStart(2, '0')}-${String(d.getUTCDate()).padStart(2, '0')}-${String(d.getUTCHours()).padStart(2, '0')}${String(d.getUTCMinutes()).padStart(2, '0')}`;
      const b: P.BackupInfo = { id: `lumen-${s}${st.backups.some((x) => x.id === `lumen-${s}.lumenbackup`) ? '-2' : ''}.lumenbackup`, at: now, bytes: 4_823_000, why: 'hand', counts: { projects: m.w.projects.length, threads: m.w.threads.length, messages: m.w.threads.length * 38 }, version: '0.1.0' };
      await wait(m, 400);
      st.backups.unshift(b);
      return structuredClone(b);
    }
    case 'backup.look': {
      const b = st.backups.find((x) => x.id === p.id);
      if (!b) throw new EngineError('not-found', 'no such backup');
      const d = new Date(now);
      return { backup: structuredClone(b), now: { projects: m.w.projects.length, threads: m.w.threads.length, messages: m.w.threads.length * 38 }, keptAs: `lumen-${d.toISOString().slice(0, 10)}-${String(d.getUTCHours()).padStart(2, '0')}${String(d.getUTCMinutes()).padStart(2, '0')}-before-restore.lumenbackup`, working: m.w.threads.filter((t) => t.shell.run === 'working').length };
    }
    case 'backup.restore':
    case 'backup.reset': {
      if (method === 'backup.reset' && !p.sure) throw new EngineError('bad-request', 'Reset Workspace needs sure: true');
      if (method === 'backup.restore' && !st.backups.some((x) => x.id === p.id)) throw new EngineError('not-found', 'no such backup');
      st.backups.unshift({ ...st.backups[0], id: `lumen-before-${method === 'backup.reset' ? 'reset' : 'restore'}-${now}.lumenbackup`, at: now, why: method === 'backup.reset' ? 'beforeReset' : 'beforeRestore', counts: { projects: m.w.projects.length, threads: m.w.threads.length, messages: m.w.threads.length * 38 } });
      k.restarts++;
      setTimeout(() => m.reconnect(), 50);
      return {};
    }
    case 'backup.save':
      local();
      return { path: `${String(p.folder)}/${String(p.id)}` };
    case 'backup.import': {
      local();
      const path = String(p.path);
      if (!path.endsWith('.lumenbackup')) throw new EngineError('bad-request', "this file is not a backup of Lumen's");
      const b: P.BackupInfo = { id: path.split(/[\\/]/).pop()!.replace('.lumenbackup', '-kept.lumenbackup'), at: now - 12 * D, bytes: 3_900_000, why: 'kept', counts: { projects: 2, threads: 17, messages: 640 }, version: '0.1.0' };
      st.backups.splice(1, 0, b);
      return structuredClone(b);
    }
    case 'engine.restart':
      k.restarts++;
      setTimeout(() => m.reconnect(), 50);
      return {};
    case 'cli.path':
      local();
      st.cli = cli(m, !!p.on);
      return structuredClone(st.cli);
  }
  throw new EngineError('bad-request', `no method ${method}`);
}

/** The checkers: Repair by itself did something, as the engine says it. */
export function didNow(m: Inside) {
  const k = kept(m);
  const e: P.DidEntry = { id: `did_${Date.now()}`, at: m.opts.now(), check: 'leftovers', outcome: 'done', words: 'Leftover files: Took out 3 leftover files.' };
  k.st.did.unshift(e);
  m.emit('health.did', { entries: [e] });
}
