// IMPORT.md (r14-import) in the MockEngine: import.sources, .plan, .start and .stop as lumen-engine answers them
// (crates/lumen-engine/src/import/), against made-up histories. Loaded the first time one is called. An import
// counts through its threads on timers (a few seconds for the demo's), sends its progress as `import` events at
// about four a second, and makes a handful of real imported threads (done, marked imported) so the lists show them.
// `?import=` picks a scene: none (nothing found), one (Claude Code alone), worst (long names, a damaged source, a
// big history), done (each already imported); absent, the demo's.
import type * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import { blankShell, uid, type MockThread, type World } from './world';

type ImportW = World & { importJob?: P.ImportJob; importDone?: Partial<Record<P.ImportApp, number>>; importStop?: boolean; importAt?: Partial<Record<P.ImportApp, number>> };
interface Inside {
  w: ImportW;
  threads: Map<string, MockThread>;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  now(): number;
  later(fn: () => void, ms: number): unknown;
  opts: { speed: number; still: boolean };
}

const scene = (): string => (typeof location !== 'undefined' ? (new URLSearchParams(location.search).get('import') ?? '') : '');
const DAY = 86_400_000;

function sources(x: Inside): P.ImportSource[] {
  const now = x.now();
  const home = homeOf(x);
  const sep = home.includes('\\') ? '\\' : '/';
  const at = (p: string) => home + sep + p.split('/').join(sep);
  const s = scene();
  if (s === 'none') return [];
  const peek = (rows: [string, number, string | undefined, number][]): P.ImportPeek[] =>
    rows.map(([title, ago, folder, messages]) => ({ title, at: now - ago, ...(folder ? { folder: at(folder) } : {}), messages }));
  const all: P.ImportSource[] = [
    {
      app: 'claude',
      place: '~/.claude/projects',
      threads: 212,
      imported: 0,
      newest: now - 2 * 3600_000,
      continues: true,
      peek: peek([
        ['Fix the flaky upload test', 2 * 3600_000, 'code/lumen', 14],
        ['Rename the settings keys', 26 * 3600_000, 'code/lumen', 6],
        ['Why is the build slow on CI?', 3 * DAY, 'code/site', 22],
        ['What is my disk usage?', 5 * DAY, undefined, 2],
        ['Draft the release notes', 9 * DAY, 'code/lumen', 9],
      ]),
    },
    {
      app: 'lumen',
      place: '~/.lumen-server/workspace',
      threads: 84,
      imported: 0,
      newest: now - 12 * DAY,
      continues: true,
      peek: peek([
        ['Shipping rates', 12 * DAY, 'code/shop', 31],
        ['Recipe ideas', 20 * DAY, undefined, 4],
      ]),
    },
    {
      app: 't3code',
      place: '~/.t3/userdata',
      threads: 126,
      imported: 0,
      newest: now - 40 * 60_000,
      continues: true,
      peek: peek([
        ['Coupon codes', 40 * 60_000, 'code/shop', 18],
        ['Worktree fix', 2 * DAY, 'code/shop', 7],
      ]),
    },
    {
      app: 'codex',
      place: '~/.codex/sessions',
      threads: 38,
      imported: 0,
      newest: now - 4 * DAY,
      continues: true,
      peek: peek([['Files in the shop', 4 * DAY, 'code/shop', 3]]),
    },
  ];
  let list = s === 'one' ? all.slice(0, 1) : all;
  if (s === 'worst') {
    list = [
      { ...all[0], threads: 10_412, peek: peek([['A very long title that goes on and on about what the agent should change in the settings and the sync code before Friday', 60_000, 'code/a-very-long-folder-name/with/many/levels/inside/it/before/the/project', 1_204], ...all[0].peek.slice(1).map((p) => [p.title, now - p.at, p.folder?.slice(home.length + 1), p.messages] as [string, number, string | undefined, number])]) },
      { app: 't3code', place: '~/.t3/userdata', threads: 0, imported: 0, peek: [], problem: 'newer' },
      { app: 'opencode', place: '~/.local/share/opencode', threads: 0, imported: 0, peek: [], problem: 'unreadable' },
      all[1],
      all[3],
      { app: 'pi', place: '~/.pi/agent/sessions', threads: 1, imported: 0, newest: now - 30 * DAY, continues: true, peek: peek([['Line count', 30 * DAY, 'code/shop', 2]]) },
    ];
  }
  const done = x.w.importDone ?? {};
  // Round 23 settings (polish 21): the demo's Claude Code was brought in yesterday (32 new since) and its Codex on
  // 2 Dec (4 new since), as the drawing has them; an import here moves its source's time.
  const was: Partial<Record<P.ImportApp, [number, number]>> = s === '' || s === 'worst' ? { claude: [180, now - DAY], codex: [34, now - 3 * DAY] } : {};
  const atOf = x.w.importAt ?? {};
  return list.map((src) => {
    const before = was[src.app];
    const n = s === 'done' ? src.threads : Math.min(src.threads, Math.max(done[src.app] ?? 0, before?.[0] ?? 0));
    const lastAt = atOf[src.app] ?? (s === 'done' ? now - 2 * DAY : before?.[1]);
    return { ...src, imported: n, ...(lastAt && n ? { lastAt } : {}) };
  });
}

/** The demo's home folder: where its projects are (`/Users/dev/Developer/lumen` → `/Users/dev`). */
function homeOf(x: Inside): string {
  const p = x.w.projects[0]?.path ?? '/Users/sam/code';
  const win = /^[A-Za-z]:\\/.test(p);
  const parts = p.split(win ? '\\' : '/');
  return parts.slice(0, 3).join(win ? '\\' : '/') || '/Users/sam';
}

function plan(x: Inside, app: P.ImportApp): P.ImportPlan {
  const src = sources(x).find((s) => s.app === app);
  if (!src || src.problem) throw new EngineError('not-found', "that app's history is not on this computer");
  const ps = x.w.projects;
  const home = homeOf(x);
  const total = src.threads;
  const places: P.ImportPlace[] = [];
  let left = total;
  const take = (n: number) => {
    const k = Math.min(left, n);
    left -= k;
    return k;
  };
  for (const [i, p] of ps.slice(0, 3).entries()) {
    const n = take([Math.ceil(total * 0.45), Math.ceil(total * 0.2), Math.ceil(total * 0.1)][i]);
    if (n) places.push({ folder: p.path, threads: n, projectId: p.id, name: p.name });
  }
  const fresh = take(Math.ceil(total * 0.12));
  if (fresh) places.push({ folder: `${home}/code/site`, threads: fresh, name: 'site' });
  const gone = take(Math.ceil(total * 0.05));
  if (gone) places.push({ folder: `${home}/old/tool`, threads: gone, name: 'tool', gone: true });
  return { app, places, noProject: left, threads: total, already: src.imported };
}

function start(x: Inside, app: P.ImportApp): { job: P.ImportJob } {
  if (x.w.importJob && (x.w.importJob.state === 'reading' || x.w.importJob.state === 'writing')) throw new EngineError('conflict', 'an import is running');
  const src = sources(x).find((s) => s.app === app);
  if (!src || src.problem) throw new EngineError('not-found', "that app's history is not on this computer");
  const job: P.ImportJob = { id: uid('imp'), app, state: 'reading', startedAt: x.now(), total: 0, done: 0, added: 0, updated: 0 };
  x.w.importJob = job;
  x.w.importStop = false;
  const total = src.threads;
  const already = src.imported;
  const skipBad = app === 'claude' ? 2 : 0;
  const skipEmpty = app === 'claude' ? 1 : 0;
  const made = Math.min(4, Math.max(0, total - already - skipBad - skipEmpty));
  let madeSoFar = 0;
  const speed = x.opts.speed || 1;
  // About 2.5 s for the demo's, whatever its size: forty steps.
  const step = Math.max(1, Math.ceil(total / 40));
  const tick = () => {
    const j = x.w.importJob;
    if (!j || j.id !== job.id) return;
    if (x.w.importStop) {
      x.w.importJob = { ...j, state: 'stopped', endedAt: x.now() };
      x.emit('import', { job: x.w.importJob });
      return;
    }
    if (j.state === 'reading') {
      x.w.importJob = { ...j, state: 'writing', total };
      x.emit('import', { job: x.w.importJob });
      x.later(tick, 60 * speed);
      return;
    }
    const done = Math.min(total, j.done + step);
    const newOnes = Math.max(0, done - already - skipBad - skipEmpty);
    const skipped: P.ImportJob['skipped'] = [];
    if (done > already + newOnes && skipBad) skipped.push({ why: 'unreadable', count: Math.min(skipBad, done - already - newOnes) });
    if (done >= total && skipEmpty) skipped.push({ why: 'empty', count: skipEmpty });
    while (madeSoFar < made && madeSoFar < Math.ceil((newOnes / Math.max(1, total - already)) * made)) madeSoFar += make(x, app, src, madeSoFar);
    const next: P.ImportJob = { ...j, done, added: newOnes, skipped: skipped.length ? skipped : undefined, projects: app === 'claude' && done > total / 2 ? 1 : undefined };
    if (!next.skipped) delete next.skipped;
    if (!next.projects) delete next.projects;
    if (done >= total) {
      next.state = 'done';
      next.endedAt = x.now();
      x.w.importDone = { ...(x.w.importDone ?? {}), [app]: total - skipBad - skipEmpty };
      x.w.importAt = { ...(x.w.importAt ?? {}), [app]: x.now() };
    }
    x.w.importJob = next;
    x.emit('import', { job: next });
    if (next.state === 'writing') x.later(tick, 60 * speed);
  };
  x.later(tick, 60 * speed);
  return { job };
}

const AGENT: Record<P.ImportApp, string> = { claude: 'claude', codex: 'codex', lumen: 'claude', t3code: 'claude', opencode: 'opencode', pi: 'pi' };

/** One imported thread, as the engine writes it: done, its history, its first entry the imported notice. */
function make(x: Inside, app: P.ImportApp, src: P.ImportSource, i: number): number {
  const p = src.peek[i] ?? { title: `Imported thread ${i + 1}`, at: x.now() - (i + 1) * DAY, messages: 2 };
  const id = uid('t');
  const project = p.folder ? x.w.projects.find((q) => q.path === p.folder || p.folder!.endsWith('/' + q.name.toLowerCase())) : undefined;
  const agentId = x.w.agents.some((a) => a.id === AGENT[app]) ? AGENT[app] : (x.w.agents[0]?.id ?? 'fake');
  const at = p.at - 60_000;
  const shell = blankShell(id, { agentId, machineId: x.w.machineId, title: p.title, done: true, projectId: project?.id, imported: { app, at: x.now(), resumable: app !== 'pi' && !!project, ...(p.folder && !project ? { folder: p.folder } : {}) } }, at);
  shell.updatedAt = p.at;
  shell.attention = { kind: 'none', at: p.at };
  const entries: P.Entry[] = [
    { type: 'notice', id: uid('e'), at, notice: 'imported', detail: app, agentId },
    { type: 'user', id: uid('e'), at, text: p.title },
    { type: 'agent', id: uid('e'), at: at + 2000, agentId, state: 'done', text: 'Done. The change is in, and the tests pass.', steps: [{ id: uid('s'), kind: 'run', state: 'ok', startedAt: at + 3000, ms: 4200, command: 'npm test', output: ['42 passed'] }], workedMs: 9000 },
  ];
  const t: MockThread = { shell, entries, pending: [], queue: [], files: [], allowed: new Set() };
  x.w.threads.push(t);
  x.threads.set(id, t);
  x.emit('shell', { thread: shell });
  return 1;
}

export async function handle(x: Inside, method: string, p: unknown): Promise<unknown> {
  const q = (p ?? {}) as { app?: P.ImportApp; id?: string };
  switch (method) {
    case 'import.sources':
      return { sources: sources(x), ...(x.w.importJob ? { job: x.w.importJob } : {}) };
    case 'import.plan':
      return plan(x, q.app!);
    case 'import.start':
      return start(x, q.app!);
    case 'import.stop':
      if (!x.w.importJob || x.w.importJob.id !== q.id) throw new EngineError('not-found', 'no such import');
      x.w.importStop = true;
      return {};
  }
  throw new EngineError('bad-request', method);
}
