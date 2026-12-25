// Health (docs/HEALTH.md, round 9 lane repair): the runtime checks of its methods, event and objects. Not in the first
// script: the tests merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { arr, bool, id, int, lit, num, obj, opt, str, type Check } from './schema';

const time = num;
const empty = obj({});
export const HealthCheck = obj({ id: str, title: str, level: lit('ok', 'warn', 'fail', 'fixed', 'couldnt'), words: str, fix: opt(str), go: opt(str) });
export const HealthRun = obj({ kind: lit('look', 'repair', 'byItself'), at: time, checks: arr(HealthCheck) });
export const DidEntry = obj({ id, at: time, check: str, outcome: lit('done', 'couldnt'), words: str });
export const CrashRecord = obj({ id, at: time, words: str, place: opt(str), version: str });
const BackupCounts = obj({ projects: int, threads: int, messages: int });
export const BackupInfo = obj({ id: str, at: time, bytes: int, why: lit('auto', 'hand', 'beforeRestore', 'beforeReset', 'kept'), counts: BackupCounts, version: str });
export const CliState = obj({ onPath: bool, added: bool, command: opt(str), file: opt(str), lines: opt(str), note: opt(str) });
export const HealthState = obj({
  selfRepair: bool,
  lastLook: opt(time),
  lastRun: opt(HealthRun),
  did: arr(DidEntry),
  crashes: arr(CrashRecord),
  backups: arr(BackupInfo),
  cli: opt(CliState),
  working: int,
});
const bid = obj({ id: str });

export const HEALTH_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'health.get': { params: empty, reply: HealthState },
  'health.check': { params: empty, reply: HealthRun },
  'health.repair': { params: empty, reply: HealthRun },
  'health.set': { params: obj({ selfRepair: bool }), reply: HealthState },
  'health.report': { params: obj({ log: opt(bool), paths: opt(bool), names: opt(bool) }), reply: obj({ text: str, name: str }) },
  'health.clearCrashes': { params: empty, reply: HealthState },
  'backup.make': { params: empty, reply: BackupInfo },
  'backup.look': { params: bid, reply: obj({ backup: BackupInfo, now: BackupCounts, keptAs: str, working: int }) },
  'backup.restore': { params: bid, reply: empty },
  'backup.reset': { params: obj({ sure: bool }), reply: empty },
  'backup.save': { params: obj({ id: str, folder: str }), reply: obj({ path: str }) },
  'backup.import': { params: obj({ path: str }), reply: BackupInfo },
  'engine.restart': { params: empty, reply: empty },
  'cli.path': { params: obj({ on: bool }), reply: CliState },
};
export const HEALTH_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = { 'health.did': obj({ entries: arr(DidEntry) }) };
export const HEALTH_OBJECTS = { HealthState, HealthRun, BackupInfo, CrashRecord, CliState } as const;
