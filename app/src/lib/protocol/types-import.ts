// IMPORT.md (r14-import): threads brought in from old Lumen, T3 Code and the agents' own histories on a computer.
// The engine's types are crates/lumen-proto/src/import.rs; these must match them exactly.
import type { Id, Time } from './types';

type Empty = Record<string, never>;

export type ImportApp = 'lumen' | 't3code' | 'claude' | 'codex' | 'opencode' | 'pi';
export const IMPORT_APPS: readonly ImportApp[] = ['lumen', 't3code', 'claude', 'codex', 'opencode', 'pi'];

/** `ThreadShell.imported`: the thread came from another app. */
export interface ImportedFrom {
  app: ImportApp;
  at: Time;
  /** Its agent's own session is kept: the next message carries it on there. Absent: a new session told of the
   *  conversation so far. */
  resumable?: boolean;
  /** The folder it ran in, where that is not its project's. */
  folder?: string;
}
export interface ImportPeek {
  title: string;
  at: Time;
  folder?: string;
  messages: number;
}
export interface ImportSource {
  app: ImportApp;
  place: string;
  threads: number;
  imported: number;
  newest?: Time;
  peek: ImportPeek[];
  continues?: boolean;
  problem?: 'unreadable' | 'newer';
  /** Round 23 settings (polish 21): when a thread of it last came into Lumen; absent: never. */
  lastAt?: Time;
}
export interface ImportPlace {
  folder: string;
  threads: number;
  projectId?: Id;
  name: string;
  gone?: boolean;
}
export interface ImportPlan {
  app: ImportApp;
  places: ImportPlace[];
  noProject: number;
  threads: number;
  already: number;
}
export type ImportState = 'reading' | 'writing' | 'done' | 'stopped' | 'failed';
export type ImportSkipWhy = 'unreadable' | 'empty' | 'carried-on' | 'deleted' | 'side';
export interface ImportJob {
  id: Id;
  app: ImportApp;
  state: ImportState;
  startedAt: Time;
  endedAt?: Time;
  total: number;
  done: number;
  added: number;
  updated: number;
  projects?: number;
  skipped?: { why: ImportSkipWhy; count: number }[];
  error?: string;
}

export interface ImportMethods {
  'import.sources': { params: Empty; reply: { sources: ImportSource[]; job?: ImportJob } };
  'import.plan': { params: { app: ImportApp }; reply: ImportPlan };
  'import.start': { params: { app: ImportApp }; reply: { job: ImportJob } };
  'import.stop': { params: { id: Id }; reply: Empty };
}
