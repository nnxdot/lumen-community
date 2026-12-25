// What a MockEngine holds, and the scripts its fake agents follow.
import type * as P from '../../protocol/types';

/** One thing a fake agent does. A run is a list of these, played in order. */
export type Act =
  | { t: 'think'; ms: number }
  | { t: 'read'; path: string; ms: number; detail?: string }
  | { t: 'search'; detail: string; ms: number }
  | { t: 'edit'; path: string; add: number; del: number; ms: number; write?: boolean; detail?: string }
  | { t: 'tool'; title: string; ms: number; detail?: string }
  | { t: 'say'; text: string; words?: number }
  | { t: 'plan'; rows: P.PlanRow[] }
  | { t: 'planState'; index: number; state: P.PlanRow['state'] }
  | {
      t: 'run';
      command: string;
      cwd?: string;
      lines: string[];
      exit?: number;
      /** ms between output batches */
      every?: number;
      reason?: string;
      /** played when the person denies the command */
      denied?: Act[];
      /** continue a step already running in the data set */
      stepId?: string;
    }
  | {
      t: 'ask';
      text: string;
      choices: { title: string; detail?: string }[];
      allowText?: boolean;
      /** Round 9, lane cards: any that apply, a short name, and more questions asked with it. */
      multi?: boolean;
      header?: string;
      more?: P.QuestionPart[];
      /** played after the answer, by choice index; -1 for an answer in words */
      then?: Record<number, Act[]>;
    }
  | { t: 'fail'; message: string; log?: string[]; exit?: number }
  | { t: 'change'; files: ReviewFileSpec[] }
  | { t: 'wait'; ms: number }
  | { t: 'flood'; chars: number; chunk: number };

export interface ReviewFileSpec {
  path: string;
  status?: P.FileStatus;
  from?: string;
  add: number;
  del: number;
  binary?: boolean;
  viewed?: boolean;
  /** Real lines; otherwise the lines are made from the path and the counts. */
  lines?: P.DiffLine[];
  /** A generated file: this many lines, made on demand. */
  generated?: number;
  /** What of its change is staged (review-stage), and which hunks. */
  staged?: 'all' | 'part';
  stagedHunks?: number[];
}

export interface MockThread {
  shell: P.ThreadShell;
  entries: P.Entry[];
  pending: P.Pending[];
  queue: P.QueuedMessage[];
  draft?: string;
  files: ReviewFileSpec[];
  /** What the agent does next: after the pending is answered, or straight away when working. */
  resume?: Act[];
  /** Commands and paths allowed from now on in this thread. */
  allowed: Set<string>;
  // round 2 (PROTOCOL-2.md), kept by mock/work.ts
  /** The files as they were before each message ran, by checkpoint id. */
  cps?: Map<string, ReviewFileSpec[]>;
  restores?: P.Restore[];
  commands?: P.SlashCommand[];
  commits?: P.Commit[];
  /** Merging this thread conflicts; committing it is refused by a hook (the worst data). */
  conflict?: string;
  hook?: string;
  /** Move to a worktree when the run ends (thread.isolate while working). */
  isolate?: { base?: string; carry?: boolean };
  /** When the person last marked it done, for the day's tallies (POLISH.md 20); a seeded done thread counts by its
   *  updatedAt. */
  doneAt?: number;
}

export interface World {
  machineId: P.Id;
  machines: P.Machine[];
  agents: P.Agent[];
  projects: P.Project[];
  usage: P.Usage[];
  threads: MockThread[];
  /** Other devices (REMOTE.md): the listener, the paired devices, a code while one waits. */
  remote: P.RemoteState;
  /** r24-reply: the stand-in records each top-level step's place among its reply's words (`textAt`) and the plan's
   *  (`planAt`), as the engine does from round 24. Off in the other sets, whose checkers draw replies as before. */
  order?: boolean;
  /** Round 2's state, made by mock/work.ts when first needed. */
  work?: unknown;
  /** Settings (SETTINGS.md), kept by mock/settings.ts; the ACP agents as acp-agents.json would list them. */
  settings?: P.Settings;
  acp?: { id: string; name?: string; command: string; arguments: string[]; env: Record<string, string>; bot?: boolean }[];
  /** r11-more: the other instances of agents (agent-instances.json). */
  instances?: P.AgentInstance[];
  hostName?: string;
  /** ACCOUNT.md: the account's state, kept by mock/account.ts. */
  account?: P.AccountState;
  startedAt?: number;
}

export const ASKS_ALL: P.Agent['access'] = { plan: 'asks', acceptEdits: 'asks', auto: 'reviewed', fullAccess: 'unasked' };

export function agent(id: string, name: string, mark: string, models: string[], extra: Partial<P.Agent> = {}): P.Agent {
  return {
    id,
    name,
    mark,
    installed: true,
    version: '1.0.0',
    models: models.map((m) => ({ id: m.toLowerCase().replace(/[^a-z0-9]+/g, '-'), name: m })),
    ...(models[0] ? { defaultModel: models[0].toLowerCase().replace(/[^a-z0-9]+/g, '-') } : {}),
    access: ASKS_ALL,
    ...extra,
  };
}

let n = 0;
export const uid = (p: string) => `${p}-${(++n).toString(36)}`;

export function blankShell(id: string, over: Partial<P.ThreadShell> & Pick<P.ThreadShell, 'agentId' | 'machineId'>, at: number): P.ThreadShell {
  return {
    id,
    title: '',
    access: 'acceptEdits',
    createdAt: at,
    updatedAt: at,
    run: 'idle',
    attention: { kind: 'none', at },
    unread: false,
    done: false,
    queued: 0,
    ...over,
  };
}
