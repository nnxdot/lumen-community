// Schedules in the MockEngine (docs/SCHEDULES.md): list, create, update, pause, remove, run now, runs and next, as
// lumen-engine does them, without a timer (a mock's schedules run only when Run now is pressed, so the browser's
// demo and the checkers stay idle). Loaded the first time a schedule method is called. The demo's data set has
// three, the worst one 100 with long names; the others none.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import { uid } from './world';
import type { World, MockThread } from './world';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  create(q: P.Params<'thread.create'>): { threadId: string };
}

interface Book {
  list: P.Schedule[];
  runs: Map<string, P.ScheduleRun[]>;
  paused: boolean;
  /** schedule id -> the thread its working run is in */
  live: Map<string, string>;
}

const books = new WeakMap<World, Book>();
const watched = new WeakSet<object>();
const H = 3_600_000;
const bad = (m: string) => new EngineError('bad-request', m);

/** The first time after `after` that `w` runs, in this browser's time zone. */
export function nextAfter(w: P.ScheduleWhen, after: number): number | undefined {
  // CHANNELS.md: started by a webhook, never by a time.
  if (w.kind === 'hook' || w.kind === 'ci') return undefined;
  if (w.kind === 'once') return w.at > after ? w.at : undefined;
  if (w.kind === 'hours') return w.from > after ? w.from : w.from + (Math.floor((after - w.from) / (w.every * H)) + 1) * w.every * H;
  // Daily and cron: minute by minute through the next days (a mock's lists are short).
  const match = matcher(w);
  if (!match) return undefined;
  const d = new Date(after);
  d.setSeconds(0, 0);
  for (let i = 0; i < 60 * 24 * 32; i++) {
    d.setMinutes(d.getMinutes() + 1);
    if (match(d)) return d.getTime();
  }
  return undefined;
}
function matcher(w: P.ScheduleWhen): ((d: Date) => boolean) | null {
  if (w.kind === 'daily') {
    const [h, m] = w.time.split(':').map(Number);
    const days = w.days?.length ? w.days : [0, 1, 2, 3, 4, 5, 6];
    return (d) => d.getHours() === h && d.getMinutes() === m && days.includes(d.getDay());
  }
  if (w.kind !== 'cron') return null;
  const f = w.line.trim().split(/\s+/);
  if (f.length !== 5) return null;
  const set = (s: string, lo: number, hi: number) => {
    const out = new Set<number>();
    for (const item of s.split(',')) {
      const [r, st] = item.split('/');
      const step = st ? Number(st) : 1;
      const [a, b] = r === '*' ? [lo, hi] : r.includes('-') ? r.split('-').map(Number) : [Number(r), st ? hi : Number(r)];
      if (!(step >= 1) || !(a >= lo) || !(b <= hi) || a > b) return null;
      for (let v = a; v <= b; v += step) out.add(v);
    }
    return out;
  };
  const [mi, ho, dm, mo, dw] = [set(f[0], 0, 59), set(f[1], 0, 23), set(f[2], 1, 31), set(f[3], 1, 12), set(f[4], 0, 7)];
  if (!mi || !ho || !dm || !mo || !dw) return null;
  const anyDom = f[2].startsWith('*'),
    anyDow = f[4].startsWith('*');
  return (d) => {
    const dom = dm.has(d.getDate()),
      dow = dw.has(d.getDay()) || (d.getDay() === 0 && dw.has(7));
    const day = anyDom && anyDow ? true : anyDom ? dow : anyDow ? dom : dom || dow;
    return mi.has(d.getMinutes()) && ho.has(d.getHours()) && mo.has(d.getMonth() + 1) && day;
  };
}

function check(w: P.ScheduleWhen, now: number) {
  if (w.kind === 'once' && w.at <= now) throw bad('that time has passed');
  if (w.kind === 'daily' && !/^([01]?\d|2[0-3]):[0-5]\d$/.test(w.time)) throw bad(`“${w.time}” is not a time: write it as 09:00`);
  if (w.kind === 'hours' && !(w.every >= 1 && w.every <= 168)) throw bad('every 1 to 168 hours');
  if (w.kind === 'cron') {
    if (w.line.trim().split(/\s+/).length !== 5) throw bad('a cron line has five fields (minute, hour, day of the month, month, day of the week)');
    if (!matcher(w)) throw bad('this cron line does not read');
  }
  if (w.kind === 'hook' || w.kind === 'ci') return;
  if (nextAfter(w, now) === undefined) throw bad('this never runs');
}

function seed(w: World, now: number): Book {
  const b: Book = { list: [], runs: new Map(), paused: false, live: new Map() };
  const demo = w.projects.some((p) => p.id === 'p-lumen' && p.name === 'lumen');
  const worst = w.projects[0]?.name.startsWith('lumen-relay-staging');
  const base = (id: string, name: string, when: P.ScheduleWhen, over: Partial<P.Schedule> = {}): P.Schedule => ({
    id,
    name,
    agentId: w.agents.find((a) => a.installed && !a.problem && !a.bot)?.id ?? 'fake',
    access: 'auto',
    worktree: false,
    text: 'Check the nightly build and fix what failed. Start with @ci/nightly.yml',
    when,
    thread: 'new',
    overlap: 'skip',
    catchUp: 60,
    dayMost: 24,
    on: true,
    by: 'person',
    createdAt: now - 20 * 24 * H,
    updatedAt: now - 2 * 24 * H,
    failures: 0,
    ...over,
  });
  if (demo) {
    const t = [...w.projects].sort((a, b) => a.order - b.order);
    const nightly = base('sc-nightly', 'Nightly build', { kind: 'daily', time: '09:00', days: [1, 2, 3, 4, 5] }, { projectId: t[0]?.id, model: w.agents[0]?.models[0]?.id });
    const deps = base('sc-deps', 'Dependency check', { kind: 'cron', line: '0 8 * * 1' }, { projectId: t[1]?.id ?? t[0]?.id, access: 'acceptEdits', text: 'Look for outdated dependencies and open one pull request with the safe updates.', failures: 1, look: 'failed' });
    const tidy = base('sc-tidy', 'Tidy merged branches', { kind: 'hours', every: 6, from: now - 30 * H }, { thread: 'keep', on: false, offWhy: 'person', text: 'List the branches merged into main and delete them.' });
    for (const s of [nightly, deps, tidy]) if (s.on) s.nextAt = nextAfter(s.when, now);
    b.list.push(nightly, deps, tidy);
    const run = (s: P.Schedule, ago: number, state: P.ScheduleRunState, extra: Partial<P.ScheduleRun> = {}): P.ScheduleRun => ({ id: uid('sr'), scheduleId: s.id, dueAt: now - ago, at: now - ago, state, endedAt: now - ago + 6 * 60_000, ...extra });
    b.runs.set(nightly.id, [run(nightly, 5 * H, 'done'), run(nightly, 29 * H, 'done'), run(nightly, 53 * H, 'missed', { at: now - 50 * H }), run(nightly, 77 * H, 'done')]);
    b.runs.set(deps.id, [run(deps, 26 * H, 'failed', { detail: 'npm outdated exited with 1: the registry did not answer' }), run(deps, 7 * 24 * H, 'done')]);
    b.runs.set(tidy.id, [run(tidy, 40 * H, 'skipped', { why: 'overlap', count: 2 }), run(tidy, 46 * H, 'done')]);
    for (const s of b.list) s.last = b.runs.get(s.id)?.[0];
  } else if (worst) {
    const long = 'Check every staging relay and every mailbox for messages that never arrived and write down why';
    for (let i = 0; i < 100; i++) {
      const s = base(`sc-w${i}`, `${long} ${i + 1}`.slice(0, 80), i % 3 ? { kind: 'cron', line: `${i % 60} */${(i % 5) + 1} * * 1-5` } : { kind: 'daily', time: '23:59', days: [0, 6] }, { projectId: w.projects[i % w.projects.length]?.id, text: long.repeat(20) });
      if (i % 4 === 0) s.look = i % 8 ? 'failed' : 'missed';
      if (i % 7 === 0) Object.assign(s, { on: false, offWhy: 'failures', failures: 3, look: 'paused' });
      if (s.on) s.nextAt = nextAfter(s.when, now);
      s.last = { id: uid('sr'), scheduleId: s.id, dueAt: now - H, at: now - H, state: s.look === 'failed' ? 'failed' : s.look === 'missed' ? 'missed' : 'done', ...(s.look === 'failed' ? { detail: long.repeat(4).slice(0, 500) } : {}), endedAt: now };
      b.runs.set(s.id, [s.last]);
      b.list.push(s);
    }
  }
  return b;
}

function book(m: Inside) {
  let b = books.get(m.w);
  if (!b) {
    b = seed(m.w, Date.now());
    books.set(m.w, b);
  }
  // A working run ends with its thread: the mock reads its own shell events.
  if (!watched.has(m)) {
    watched.add(m);
    const emit = m.emit.bind(m);
    m.emit = ((event: P.EventName, data: unknown) => {
      emit(event as never, data as never);
      if (event === 'shell') ended(m, (data as { thread: P.ThreadShell }).thread);
    }) as Inside['emit'];
  }
  return b;
}

function ended(m: Inside, t: P.ThreadShell) {
  const b = books.get(m.w);
  if (!b || t.run === 'working' || t.run === 'waiting') return;
  for (const [sid, tid] of b.live) {
    if (tid !== t.id) continue;
    b.live.delete(sid);
    const s = b.list.find((x) => x.id === sid);
    const r = s?.last;
    if (!s || !r || r.state !== 'working') continue;
    r.state = t.run === 'failed' ? 'failed' : t.attention.kind === 'stopped' ? 'stopped' : 'done';
    if (r.state === 'failed') r.detail = t.attention.detail;
    r.endedAt = Date.now();
    if (r.state === 'failed') {
      s.failures += 1;
      s.look = 'failed';
      if (s.failures >= 3) Object.assign(s, { on: false, offWhy: 'failures', look: 'paused', nextAt: undefined });
    } else if (r.state === 'done') {
      s.failures = 0;
      delete s.look;
    }
    changed(m, s);
  }
}

function changed(m: Inside, s: P.Schedule) {
  s.updatedAt = Date.now();
  for (const k of Object.keys(s) as (keyof P.Schedule)[]) if (s[k] === undefined) delete s[k];
  m.emit('schedule', { schedule: s });
}

function find(b: Book, id: string) {
  const s = b.list.find((x) => x.id === id);
  if (!s) throw new EngineError('not-found', 'no such schedule');
  return s;
}

function apply(m: Inside, s: P.Schedule, q: Partial<P.ScheduleParams> & { seen?: boolean }, now: number) {
  if (q.name !== undefined) {
    const n = q.name.trim();
    if (!n) throw bad('a schedule has a name');
    if (n.length > 80) throw bad('a name is at most 80 characters');
    s.name = n;
  }
  if (q.text !== undefined) {
    if (!q.text.trim()) throw bad('the prompt is empty');
    s.text = q.text;
  }
  if (q.agentId !== undefined) {
    if (!m.w.agents.some((a) => a.id === q.agentId)) throw new EngineError('not-found', `no agent ${q.agentId}`);
    if (q.agentId !== s.agentId) {
      delete s.model;
      delete s.effort;
    }
    s.agentId = q.agentId;
  }
  if (q.model !== undefined) s.model = q.model || undefined;
  if (q.effort !== undefined) s.effort = q.effort || undefined;
  if (q.access !== undefined) s.access = q.access;
  if (q.projectId !== undefined) {
    if (q.projectId && !m.w.projects.some((p) => p.id === q.projectId)) throw new EngineError('not-found', 'no such project');
    s.projectId = q.projectId || undefined;
  }
  if (q.worktree !== undefined) s.worktree = q.worktree;
  if (s.worktree && !m.w.projects.find((p) => p.id === s.projectId)?.isGit) throw new EngineError('conflict', 'a worktree needs a project that is a git repository');
  if (q.when !== undefined) {
    check(q.when, now);
    s.when = q.when.kind === 'daily' ? { kind: 'daily', time: q.when.time, ...(q.when.days?.length && q.when.days.length < 7 ? { days: [...new Set(q.when.days)].sort() } : {}) } : q.when;
  }
  if (q.thread !== undefined) s.thread = q.thread;
  if (q.overlap !== undefined) s.overlap = q.overlap;
  if (q.catchUp !== undefined) {
    if (!(q.catchUp >= 0 && q.catchUp <= 1440)) throw bad('a run is caught up at most 1440 minutes late');
    s.catchUp = q.catchUp;
  }
  if (q.dayMost !== undefined) {
    if (!(q.dayMost >= 1 && q.dayMost <= 96)) throw bad('1 to 96 runs a day');
    s.dayMost = q.dayMost;
  }
  if (q.on !== undefined) {
    if (q.on && !s.on) {
      s.failures = 0;
      delete s.look;
    }
    s.on = q.on;
    s.offWhy = q.on ? undefined : 'person';
  }
  if (q.seen) delete s.look;
  // CHANNELS.md: each run a job of this bot.
  if (q.botId !== undefined) s.botId = q.botId || undefined;
}

export async function handle(m: Inside, method: P.Method, p: unknown): Promise<unknown> {
  const b = book(m);
  const now = Date.now();
  const q = p as Record<string, unknown>;
  switch (method) {
    case 'schedule.list':
      return { schedules: b.list, paused: b.paused };
    case 'schedule.create': {
      const c = p as P.ScheduleParams;
      if (b.list.length >= 100) throw bad('at most 100 schedules');
      const s: P.Schedule = { id: uid('sc'), name: '', agentId: '', access: c.access, worktree: false, text: '', when: c.when, thread: 'new', overlap: 'skip', catchUp: 60, dayMost: 24, on: true, by: 'person', createdAt: now, updatedAt: now, failures: 0 };
      apply(m, s, { ...c, projectId: c.projectId ?? '' }, now);
      if (s.on && !b.paused) s.nextAt = nextAfter(s.when, now);
      b.list.push(s);
      b.runs.set(s.id, []);
      changed(m, s);
      // CHANNELS.md: a schedule a webhook starts gets its address, once.
      if (s.when.kind === 'hook' || s.when.kind === 'ci') {
        const { url } = await import('./channels');
        s.hookId = `hk-${s.id}`;
        return { schedule: s, hookUrl: url(s.hookId) };
      }
      return { schedule: s };
    }
    case 'schedule.update': {
      const s = find(b, q.id as string);
      const u = p as P.ScheduleUpdateParams;
      apply(m, s, u, now);
      if (u.when || u.on !== undefined) s.nextAt = s.on && !b.paused ? nextAfter(s.when, now) : undefined;
      changed(m, s);
      return { schedule: s };
    }
    case 'schedule.pause': {
      const paused = q.paused as boolean;
      if (q.id) {
        const s = find(b, q.id as string);
        apply(m, s, { on: !paused }, now);
        s.nextAt = s.on && !b.paused ? nextAfter(s.when, now) : undefined;
        changed(m, s);
      } else if (b.paused !== paused) {
        b.paused = paused;
        for (const s of b.list)
          if (s.on) {
            s.nextAt = paused ? undefined : nextAfter(s.when, now);
            changed(m, s);
          }
        m.emit('schedules.paused', { paused });
      }
      return {};
    }
    case 'schedule.remove': {
      find(b, q.id as string);
      b.list = b.list.filter((x) => x.id !== q.id);
      b.runs.delete(q.id as string);
      m.emit('schedule.gone', { id: q.id as string });
      return {};
    }
    case 'schedule.runNow': {
      const s = find(b, q.id as string);
      if (s.last?.state === 'working') throw new EngineError('conflict', 'its last run is still working');
      const r: P.ScheduleRun = { id: uid('sr'), scheduleId: s.id, dueAt: now, at: now, state: 'working', why: 'now' };
      const kept = s.thread === 'keep' && s.keptThreadId && m.threads.get(s.keptThreadId);
      let tid: string;
      if (kept) {
        tid = s.keptThreadId!;
        await (m as unknown as { call(x: string, y: unknown): Promise<unknown> }).call('thread.send', { id: tid, text: s.text });
      } else {
        tid = m.create({ ...(s.projectId ? { projectId: s.projectId } : {}), agentId: s.agentId, ...(s.model ? { model: s.model } : {}), ...(s.effort ? { effort: s.effort } : {}), access: s.access, text: s.text }).threadId;
        const t = m.threads.get(tid)!;
        t.shell.title = `${s.name} · ${new Date(now).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })}`;
        t.shell.scheduleId = s.id;
        m.emit('shell', { thread: t.shell });
        if (s.thread === 'keep') s.keptThreadId = tid;
      }
      r.threadId = tid;
      b.live.set(s.id, tid);
      s.last = r;
      b.runs.set(s.id, [r, ...(b.runs.get(s.id) ?? [])].slice(0, 100));
      changed(m, s);
      return { run: r };
    }
    case 'schedule.runs': {
      find(b, q.id as string);
      const limit = (q.limit as number | undefined) ?? 20;
      return { runs: (b.runs.get(q.id as string) ?? []).slice(0, limit) };
    }
    case 'schedule.next': {
      const w = q.when as P.ScheduleWhen;
      check(w, now);
      const out: number[] = [];
      let after = now;
      for (let i = 0; i < ((q.count as number | undefined) ?? 3); i++) {
        const t = nextAfter(w, after);
        if (t === undefined) break;
        out.push(t);
        after = t;
      }
      return { next: out };
    }
  }
  throw bad(method);
}
