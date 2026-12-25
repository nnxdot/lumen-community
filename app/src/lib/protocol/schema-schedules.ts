// Schedules (docs/SCHEDULES.md): the runtime checks of their methods, events and objects. Not in the first script:
// the MockEngine does not check these methods' params, and the engine does; they load with the tests that merge them
// over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { arr, bool, id, int, lit, num, obj, opt, str, tagged, type Check } from './schema';

const time = num;
const access = lit('plan', 'acceptEdits', 'auto', 'fullAccess');
export const ScheduleWhen = tagged<P.ScheduleWhen>('kind', {
  once: obj({ kind: lit('once'), at: time }),
  daily: obj({ kind: lit('daily'), time: str, days: opt(arr(int)) }),
  hours: obj({ kind: lit('hours'), every: int, from: time }),
  cron: obj({ kind: lit('cron'), line: str }),
  hook: obj({ kind: lit('hook') }),
  ci: obj({ kind: lit('ci') }),
});
export const ScheduleRun = obj({
  id,
  scheduleId: id,
  dueAt: time,
  at: time,
  state: lit('working', 'done', 'failed', 'stopped', 'skipped', 'missed'),
  why: opt(lit('overlap', 'dayCap', 'cantStart', 'restarted', 'now')),
  threadId: opt(id),
  detail: opt(str),
  count: opt(int),
  endedAt: opt(time),
});
export const Schedule = obj({
  id,
  name: str,
  projectId: opt(id),
  agentId: str,
  model: opt(str),
  effort: opt(str),
  access,
  worktree: bool,
  text: str,
  when: ScheduleWhen,
  thread: lit('new', 'keep'),
  keptThreadId: opt(id),
  overlap: lit('skip', 'queue'),
  catchUp: int,
  dayMost: int,
  on: bool,
  offWhy: opt(lit('person', 'failures', 'done')),
  by: lit('person', 'bot', 'agent'),
  createdAt: time,
  updatedAt: time,
  nextAt: opt(time),
  waiting: opt(bool),
  failures: int,
  last: opt(ScheduleRun),
  look: opt(lit('failed', 'paused', 'missed')),
  botId: opt(id),
  byId: opt(id),
  byName: opt(str),
  hookId: opt(id),
});
const fields = {
  projectId: opt(id),
  model: opt(str),
  effort: opt(str),
  worktree: opt(bool),
  thread: opt(lit('new', 'keep')),
  overlap: opt(lit('skip', 'queue')),
  catchUp: opt(int),
  dayMost: opt(int),
  on: opt(bool),
  botId: opt(id),
};
export const ScheduleParams = obj({ name: str, agentId: str, access, text: str, when: ScheduleWhen, ...fields, by: opt(lit('person')) });
const ScheduleUpdateParams = obj({ id, name: opt(str), agentId: opt(str), access: opt(access), text: opt(str), when: opt(ScheduleWhen), ...fields, seen: opt(bool) });
const one = obj({ schedule: Schedule });
const made = obj({ schedule: Schedule, hookUrl: opt(str) });
const empty = obj({});

export const SCHEDULE_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'schedule.list': { params: empty, reply: obj({ schedules: arr(Schedule), paused: bool }) },
  'schedule.create': { params: ScheduleParams, reply: made },
  'schedule.update': { params: ScheduleUpdateParams, reply: made },
  'schedule.pause': { params: obj({ id: opt(id), paused: bool }), reply: empty },
  'schedule.remove': { params: obj({ id }), reply: empty },
  'schedule.runNow': { params: obj({ id }), reply: obj({ run: ScheduleRun }) },
  'schedule.runs': { params: obj({ id, limit: opt(int) }), reply: obj({ runs: arr(ScheduleRun) }) },
  'schedule.next': { params: obj({ when: ScheduleWhen, count: opt(int) }), reply: obj({ next: arr(time) }) },
};
export const SCHEDULE_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  schedule: one,
  'schedule.gone': obj({ id }),
  'schedules.paused': obj({ paused: bool }),
};
export const SCHEDULE_OBJECTS = { Schedule, ScheduleRun, ScheduleWhen } as const;

// Compile-time: each check describes its hand-written type.
type Of<C> = C extends { __t?: [infer X] } ? X : never;
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
const sameShapes: { schedule: Same<Of<typeof Schedule>, P.Schedule>; run: Same<Of<typeof ScheduleRun>, P.ScheduleRun>; params: Same<Of<typeof ScheduleParams>, P.ScheduleParams> } = {
  schedule: true,
  run: true,
  params: true,
};
void sameShapes;
