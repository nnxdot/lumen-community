// IMPORT.md (r14-import): the runtime checks of import.*, its event and its objects. Not in the first script: the
// tests merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { arr, bool, id, int, lit, num, obj, opt, str, type Check } from './schema';

const time = num;
const app = lit('lumen', 't3code', 'claude', 'codex', 'opencode', 'pi');
export const ImportedFrom = obj({ app, at: time, resumable: opt(bool), folder: opt(str) });
export const ImportPeek = obj({ title: str, at: time, folder: opt(str), messages: int });
export const ImportSource = obj({ app, place: str, threads: int, imported: int, newest: opt(time), peek: arr(ImportPeek), continues: opt(bool), problem: opt(lit('unreadable', 'newer')), lastAt: opt(time) });
export const ImportPlace = obj({ folder: str, threads: int, projectId: opt(id), name: str, gone: opt(bool) });
export const ImportPlan = obj({ app, places: arr(ImportPlace), noProject: int, threads: int, already: int });
export const ImportJob = obj({
  id,
  app,
  state: lit('reading', 'writing', 'done', 'stopped', 'failed'),
  startedAt: time,
  endedAt: opt(time),
  total: int,
  done: int,
  added: int,
  updated: int,
  projects: opt(int),
  skipped: opt(arr(obj({ why: lit('unreadable', 'empty', 'carried-on', 'deleted', 'side'), count: int }))),
  error: opt(str),
});
const empty = obj({});
export const IMPORT_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'import.sources': { params: empty, reply: obj({ sources: arr(ImportSource), job: opt(ImportJob) }) },
  'import.plan': { params: obj({ app }), reply: ImportPlan },
  'import.start': { params: obj({ app }), reply: obj({ job: ImportJob }) },
  'import.stop': { params: obj({ id }), reply: empty },
};
export const IMPORT_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = { import: obj({ job: ImportJob }) };
export const IMPORT_OBJECTS = { ImportedFrom, ImportSource, ImportPlan, ImportJob } as const;
