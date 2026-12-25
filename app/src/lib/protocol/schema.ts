// Runtime checks for the protocol's shapes. Small on purpose: no library, a few combinators.
// strict: unknown fields and unknown enum values are errors (the fixture test). Otherwise they pass,
// as PROTOCOL.md asks of a client talking to a newer engine.
import type * as P from './types';

export interface Ctx {
  strict: boolean;
  errors: string[];
}
export type Check<T> = ((v: unknown, path: string, c: Ctx) => void) & { __t?: [T]; optional?: boolean };
type Of<C> = C extends { __t?: [infer X] } ? X : never;

const kind = (v: unknown) => (v === null ? 'null' : Array.isArray(v) ? 'array' : typeof v);

export const str: Check<string> = (v, p, c) => {
  if (typeof v !== 'string') c.errors.push(`${p}: expected a string, got ${kind(v)}`);
};
export const num: Check<number> = (v, p, c) => {
  if (typeof v !== 'number' || !Number.isFinite(v)) c.errors.push(`${p}: expected a number, got ${kind(v)}`);
};
export const int: Check<number> = (v, p, c) => {
  if (typeof v !== 'number' || !Number.isInteger(v)) c.errors.push(`${p}: expected an integer, got ${kind(v)}`);
};
export const bool: Check<boolean> = (v, p, c) => {
  if (typeof v !== 'boolean') c.errors.push(`${p}: expected true or false, got ${kind(v)}`);
};
export const id: Check<string> = (v, p, c) => {
  if (typeof v !== 'string' || !/^[A-Za-z0-9_-]+$/.test(v)) c.errors.push(`${p}: expected an id, got ${JSON.stringify(v)}`);
};

export function lit<const T extends readonly (string | number)[]>(...vals: T): Check<T[number]> {
  return (v, p, c) => {
    if (!vals.includes(v as never)) {
      if (c.strict || typeof v !== typeof vals[0]) c.errors.push(`${p}: expected one of ${vals.join(', ')}, got ${JSON.stringify(v)}`);
    }
  };
}
export function opt<T>(inner: Check<T>): Check<T | undefined> {
  const f: Check<T | undefined> = (v, p, c) => {
    if (v === undefined) return;
    if (v === null) {
      c.errors.push(`${p}: an absent field is left out, never null`);
      return;
    }
    inner(v, p, c);
  };
  f.optional = true;
  return f;
}
export function arr<T>(inner: Check<T>): Check<T[]> {
  return (v, p, c) => {
    if (!Array.isArray(v)) return void c.errors.push(`${p}: expected an array, got ${kind(v)}`);
    v.forEach((x, i) => inner(x, `${p}[${i}]`, c));
  };
}
type Shape = Record<string, Check<unknown>>;
type Flat<T> = { [K in keyof T]: T[K] };
type FromShape<S extends Shape> = Flat<
  {
    [K in keyof S as undefined extends Of<S[K]> ? never : K]: Of<S[K]>;
  } & {
    [K in keyof S as undefined extends Of<S[K]> ? K : never]?: Exclude<Of<S[K]>, undefined>;
  }
>;
export function obj<S extends Shape>(shape: S): Check<FromShape<S>> {
  return (v, p, c) => {
    if (kind(v) !== 'object') return void c.errors.push(`${p}: expected an object, got ${kind(v)}`);
    const o = v as Record<string, unknown>;
    for (const [k, chk] of Object.entries(shape)) {
      if (!(k in o) && !chk.optional) c.errors.push(`${p}.${k}: missing`);
      else chk(o[k], `${p}.${k}`, c);
    }
    if (c.strict) for (const k of Object.keys(o)) if (!(k in shape)) c.errors.push(`${p}.${k}: not in PROTOCOL.md`);
  };
}
export function rec<K extends string, T>(keys: readonly K[], inner: Check<T>): Check<Record<K, T>> {
  return (v, p, c) => {
    if (kind(v) !== 'object') return void c.errors.push(`${p}: expected an object, got ${kind(v)}`);
    const o = v as Record<string, unknown>;
    for (const k of keys) {
      if (!(k in o)) c.errors.push(`${p}.${k}: missing`);
      else inner(o[k], `${p}.${k}`, c);
    }
    if (c.strict) for (const k of Object.keys(o)) if (!keys.includes(k as K)) c.errors.push(`${p}.${k}: not in PROTOCOL.md`);
  };
}
/** An object whose keys are free (an agent's id) and whose values are all one kind. */
export function dict<T>(inner: Check<T>): Check<Record<string, T>> {
  return (v, p, c) => {
    if (kind(v) !== 'object') return void c.errors.push(`${p}: expected an object, got ${kind(v)}`);
    for (const [k, x] of Object.entries(v as Record<string, unknown>)) inner(x, `${p}.${k}`, c);
  };
}
/** A union told apart by one field. */
export function tagged<T>(field: string, cases: Record<string, Check<unknown>>): Check<T> {
  return (v, p, c) => {
    if (kind(v) !== 'object') return void c.errors.push(`${p}: expected an object, got ${kind(v)}`);
    const t = (v as Record<string, unknown>)[field];
    const chk = cases[String(t)];
    if (!chk) {
      if (c.strict || typeof t !== 'string') c.errors.push(`${p}.${field}: expected one of ${Object.keys(cases).join(', ')}, got ${JSON.stringify(t)}`);
      return;
    }
    chk(v, p, c);
  };
}
export function oneOf<T>(...alts: Check<unknown>[]): Check<T> {
  return (v, p, c) => {
    const tries = alts.map((a) => {
      const cc: Ctx = { strict: c.strict, errors: [] };
      a(v, p, cc);
      return cc.errors;
    });
    if (tries.some((e) => e.length === 0)) return;
    const best = tries.reduce((a, b) => (b.length < a.length ? b : a));
    c.errors.push(...best);
  };
}

// ---------- the protocol ----------
const time = num;
const access = lit('plan', 'acceptEdits', 'auto', 'fullAccess');
const ACCESS_KEYS = ['plan', 'acceptEdits', 'auto', 'fullAccess'] as const;

export const Held = obj({ part: lit('set', 'key', 'certificate'), file: str, why: str });
export const EngineInfo = obj({ version: str, protocol: lit(1), machineId: id, features: arr(str), held: opt(arr(Held)), pq: opt(bool) });
export const Machine = obj({ id, name: str, os: lit('mac', 'windows', 'linux'), distro: opt(str), online: bool, self: bool });
export const Model = obj({ fastTier: opt(str), id: str, name: str, provider: opt(str), efforts: opt(arr(str)), paid: opt(lit('plan', 'api', 'free')) });
// AGENTS-B.md: words beside each access level an agent cannot be held to, and what a reply used.
export const AccessNotes = obj({ plan: opt(str), acceptEdits: opt(str), auto: opt(str), fullAccess: opt(str) });
export const Spent = obj({ input: opt(int), output: opt(int), cacheRead: opt(int), cacheWrite: opt(int), costUsd: opt(num) });
export const Agent = obj({
  id: str,
  name: str,
  mark: str,
  installed: bool,
  version: opt(str),
  problem: opt(lit('not-signed-in', 'too-old', 'failed-to-start', 'not-here')),
  models: arr(Model),
  defaultModel: opt(str),
  efforts: opt(arr(str)),
  access: rec(ACCESS_KEYS, lit('asks', 'reviewed', 'sandboxed', 'unasked', 'unknown')),
  can: opt(arr(lit('steer', 'images', 'files', 'fork', 'effort', 'plan', 'commands', 'tools'))),
  signIn: opt(str),
  bot: opt(bool),
  accessNotes: opt(AccessNotes),
  signedOutAt: opt(num),
  base: opt(str),
  checking: opt(bool),
  plan: opt(str),
  tint: opt(int),
  // r13-agents: signed in with an API key, found in this variable (its own values, or this computer's environment).
  apiKey: opt(obj({ name: str, own: opt(bool) })),
  // r22-updates: the newest version from its own source, whether and how Lumen can update it, and by itself.
  latest: opt(str),
  canUpdate: opt(bool),
  updateWay: opt(str),
  autoUpdate: opt(bool),
});
export const ProjectIcon = obj({ v: str, from: lit('found', 'picked'), name: str, inFolder: opt(bool) });
export const Project = obj({
  id,
  name: str,
  path: str,
  machineId: id,
  color: str,
  order: num,
  isGit: bool,
  branch: opt(str),
  working: int,
  icon: opt(ProjectIcon),
  iconLetter: opt(bool),
  repo: opt(str),
  // PROJECTS.md
  scripts: opt(arr(obj({ name: str, command: str, setup: opt(bool) }))),
  // Round 26 (PROJECTS.md): moved to another computer of hers.
  moved: opt(obj({ machineId: id, machineName: str, projectId: id, path: str, at: num })),
});
export const Attention = obj({
  kind: lit('request', 'question', 'failure', 'review', 'working', 'finished', 'stopped', 'none', 'addon'),
  at: time,
  pendingId: opt(id),
  detail: opt(str),
  tool: opt(lit('run', 'edit', 'write', 'read', 'fetch', 'other', 'plan', 'reach', 'computer')),
  startedAt: opt(time),
  exitCode: opt(int),
  addon: opt(str),
  // r23-inbox: working: the kind of the step running now.
  step: opt(lit('read', 'edit', 'write', 'run', 'search', 'fetch', 'think', 'tool', 'agent')),
});
export const Worktree = obj({ path: str, branch: str, base: str, port: opt(int) });
export const PullRequest = obj({
  number: int,
  url: str,
  state: lit('open', 'draft', 'merged', 'closed'),
  checks: lit('none', 'pending', 'passing', 'failing'),
});
export const Attachment = obj({ id, name: str, mime: str, size: int, kind: lit('image', 'file') });
export const ThreadShell = obj({
  fastModels: opt(arr(str)),
  id,
  projectId: opt(id),
  machineId: id,
  title: str,
  agentId: str,
  model: opt(str),
  effort: opt(str),
  access,
  branch: opt(str),
  createdAt: time,
  updatedAt: time,
  run: lit('idle', 'working', 'waiting', 'failed'),
  attention: Attention,
  unread: bool,
  done: bool,
  snoozedUntil: opt(time),
  change: opt(obj({ files: int, add: int, del: int })),
  queued: int,
  pinned: opt(bool),
  worktree: opt(Worktree),
  forkedFrom: opt(obj({ threadId: id, entryId: opt(id) })),
  pr: opt(PullRequest),
  ahead: opt(int),
  memoryOff: opt(bool),
  memoryGiven: opt(int),
  memoryLeft: opt(int),
  preview: opt(obj({ url: opt(str), by: lit('agent', 'person'), at: time, noticed: opt(arr(str)) })),
  scheduleId: opt(id),
  // HELPERS.md
  waitingOn: opt(obj({ agents: opt(int), commands: opt(int), watches: opt(int), what: opt(str), since: time })),
  quietSince: opt(time),
  agentWait: opt(obj({ since: time, attempt: opt(int), nextAt: opt(time), message: opt(str), model: opt(str) })),
  archived: opt(bool),
  tags: opt(arr(str)),
  folder: opt(str),
  context: opt(obj({ used: int, size: int })),
  canCompact: opt(bool),
  compacting: opt(bool),
  compactWindow: opt(int),
  lumenTools: opt(bool),
  // GITHUB.md
  prWatch: opt(obj({ number: int, tellAgent: bool, mergeWhenGreen: bool, since: time, looked: opt(time), checks: opt(lit('none', 'pending', 'passing', 'failing')), problem: opt(str) })),
  // PROTOCOL-2.md, "Undo This Turn" (round 9, lane undo)
  undoneAt: opt(time),
  sideOf: opt(obj({ threadId: id, kind: lit('chat', 'opinion', 'helper', 'reached', 'name'), entryId: opt(id), machineId: opt(id) })),
  // IMPORT.md
  imported: opt(obj({ app: lit('lumen', 't3code', 'claude', 'codex', 'opencode', 'pi'), at: time, resumable: opt(bool), folder: opt(str) })),
});
// The same shape as DiffLine below, which is declared after Step.
const StepDiffLine = obj({ kind: lit('hunk', 'context', 'add', 'del'), old: opt(int), new: opt(int), text: str });
export const Step = obj({
  id,
  kind: lit('read', 'edit', 'write', 'run', 'search', 'fetch', 'think', 'tool', 'agent'),
  state: lit('running', 'ok', 'failed', 'denied', 'stopped'),
  startedAt: time,
  ms: opt(num),
  title: opt(str),
  path: opt(str),
  add: opt(int),
  del: opt(int),
  command: opt(str),
  cwd: opt(str),
  exitCode: opt(int),
  output: opt(arr(str)),
  detailEntry: opt(id),
  detail: opt(str),
  parent: opt(id),
  // HELPERS.md
  background: opt(bool),
  watch: opt(bool),
  answer: opt(str),
  why: opt(str),
  diff: opt(arr(StepDiffLine)),
  diffMore: opt(int),
  // r17-subagents
  used: opt(obj({ tokens: opt(int), toolUses: opt(int), ms: opt(int), tools: opt(arr(str)) })),
  thread: opt(id),
  // r22-reach
  remote: opt(obj({ machineId: id, computer: str, threadId: id, agentId: str, model: opt(str), level: access, state: lit('starting', 'working', 'asks', 'finished', 'failed', 'stopped', 'offline'), at: time, since: time, last: opt(str), pending: opt(obj({ id, tool: lit('run', 'edit', 'write', 'read', 'fetch', 'other', 'plan', 'reach', 'computer'), what: str })) })),
  // r24-reply
  textAt: opt(int),
  resultAt: opt(obj({ at: time, entryId: opt(id), textAt: int, steps: int })),
});
export const PlanRow = obj({ text: str, state: lit('todo', 'doing', 'done') });
// r20-mentions (PROTOCOL-2.md, "Mentioning a model or a project").
export const Mention = obj({ kind: lit('model', 'project'), agentId: opt(str), model: opt(str), projectId: opt(id), label: opt(str), reach: opt(lit('read', 'away', 'gone')) });
export const UserEntry = obj({ type: lit('user'), via: opt(lit('telegram', 'discord', 'slack')), id, at: time, text: str, attachments: opt(arr(Attachment)), checkpoint: opt(id), steered: opt(time), unread: opt(bool), mentions: opt(arr(Mention)) });
export const AgentEntry = obj({
  type: lit('agent'),
  id,
  at: time,
  agentId: str,
  model: opt(str),
  effort: opt(str),
  state: lit('working', 'done', 'stopped', 'failed'),
  text: str,
  steps: arr(Step),
  plan: opt(arr(PlanRow)),
  // r24-reply
  planAt: opt(int),
  workedMs: opt(num),
  failure: opt(obj({ message: str, exitCode: opt(int), log: opt(arr(str)) })),
  spent: opt(Spent),
  // Round 9, lane cards (THREAD-08).
  failureKind: opt(lit('not-installed', 'signed-out', 'offline', 'limit')),
  resetsAt: opt(time),
  // r16-answer (docs/TURNS.md, "An answer carries the work on").
  goesOn: opt(bool),
});
/** BOTS.md: what a bot's notice carries (in a thread, or in its own chat). */
export const BotNote = obj({
  botId: id,
  kind: lit('answer', 'needs', 'failed', 'finished', 'limit', 'asked', 'parts', 'working', 'stuck', 'stopped', 'secret', 'channel', 'call'),
  threadId: opt(id),
  title: opt(str),
  text: opt(str),
  agentId: opt(str),
  fromBot: opt(id),
  window: opt(lit('5h', 'week', 'month')),
  pct: opt(int),
  threads: opt(arr(id)),
  sources: opt(arr(obj({ url: str, title: str }))),
  pictures: opt(arr(Attachment)),
  entryId: opt(id),
  minutes: opt(int),
  since: opt(num),
  seconds: opt(int),
});
/** R25-WAKE.md: one helper in a `helpers-told` notice. */
export const HelperTold = obj({ name: str, agentId: opt(str), model: opt(str), outcome: lit('finished', 'failed', 'stopped', 'waiting'), threadId: opt(id), computer: opt(str) });
export const NoticeEntry = obj({
  type: lit('notice'),
  id,
  at: time,
  notice: lit('stopped', 'access-changed', 'access-held', 'agent-changed', 'retried', 'engine-restarted', 'restored', 'restore-undone', 'worktree-made', 'merged', 'discarded', 'committed', 'pushed', 'pr-opened', 'bot-note', 'bot-watch', 'reverted', 'budget-stopped', 'pr-watch', 'pr-merged', 'switched', 'turn-undone', 'setup-ran', 'setup-failed', 'setup-held', 'model-changed', 'effort-changed', 'imported', 'comment', 'addon-note', 'context', 'agent-question', 'helpers-told'),
  relatedThread: opt(id), relatedEntry: opt(id),
  access: opt(access),
  applies: opt(lit('now', 'held', 'next')),
  agentId: opt(str),
  detail: opt(str),
  restoreId: opt(id),
  bot: opt(BotNote),
  fromAgentId: opt(str),
  fromModel: opt(str),
  model: opt(str),
  fromAccess: opt(access),
  fromEffort: opt(str),
  effort: opt(str),
  comment: opt(obj({ text: str, from: opt(str), guest: opt(bool) })),
  addon: opt(obj({ addonId: str, name: str, text: str })),
  helpers: opt(arr(HelperTold)),
  checkpoint: opt(str),
});
export const Entry = tagged<P.Entry>('type', { user: UserEntry, agent: AgentEntry, notice: NoticeEntry });
export const QueuedMessage = obj({ id, at: time, text: str, sendAt: opt(time), attachments: opt(arr(Attachment)), mentions: opt(arr(Mention)) });
const scope = lit('once', 'thread', 'project', 'computer', 'read');
/** A request's change (round 9, lane cards): DiffLine's shape, made here since DiffLine comes later in this file. */
const askDiffLine = obj({ kind: lit('hunk', 'context', 'add', 'del'), old: opt(int), new: opt(int), text: str });
export const RequestPending = obj({
  type: lit('request'),
  id,
  threadId: id,
  at: time,
  tool: lit('run', 'edit', 'write', 'read', 'fetch', 'other', 'plan', 'reach', 'computer'),
  title: opt(str),
  command: opt(str),
  cwd: opt(str),
  path: opt(str),
  url: opt(str),
  reason: opt(str),
  scopes: arr(scope),
  plan: opt(str),
  diff: opt(arr(askDiffLine)),
  diffMore: opt(int),
  addon: opt(str),
  // r22-reach
  reach: opt(obj({ action: lit('read', 'send', 'start'), machineId: id, computer: str, online: bool, via: opt(str), os: opt(lit('mac', 'windows', 'linux')), agentId: opt(str), agentName: opt(str), model: opt(str), project: opt(str), level: opt(access), words: opt(str), threadTitle: opt(str) })),
  // r27-computer: the app the agent asks to use (schema-computer.ts checks it in full)
  computer: opt(obj({ app: str, computer: str, level: access, more: opt(bool), alwaysAsk: opt(bool), why: opt(str), bot: opt(str) })),
  // r26-helpers: what Always covers beyond this request
  always: opt(str),
});
const choice = obj({ id, title: str, detail: opt(str) });
export const QuestionPart = obj({ text: str, choices: arr(choice), allowText: bool, multi: opt(bool), header: opt(str) });
export const QuestionPending = obj({
  type: lit('question'),
  id,
  threadId: id,
  at: time,
  text: str,
  choices: arr(choice),
  allowText: bool,
  multi: opt(bool),
  header: opt(str),
  more: opt(arr(QuestionPart)),
});
export const SecretPending = obj({
  type: lit('secret'),
  id,
  threadId: id,
  at: time,
  name: str,
  purpose: opt(str),
  delivery: lit('agent', 'env-file'),
  file: opt(str),
  ignored: opt(bool),
});
/** ADDONS.md: an add-on's install card; checked in full by schema-addons.ts (not in the first script). */
const AddonPendingSeen: Check<P.Pending> = (v, p, c) => {
  if (kind(v) !== 'object') c.errors.push(`${p}: expected an object, got ${kind(v)}`);
};
export const Pending = tagged<P.Pending>('type', { request: RequestPending, question: QuestionPending, secret: SecretPending, addon: AddonPendingSeen });
export const Restore = obj({ id, at: time, checkpoint: id, entryId: id, undone: bool });
export const SlashCommand = obj({ name: str, description: opt(str), source: lit('agent', 'lumen') });
export const ThreadDetail = obj({
  shell: ThreadShell,
  entries: arr(Entry),
  pending: arr(Pending),
  queue: arr(QueuedMessage),
  draft: opt(str),
  more: opt(bool),
  restores: opt(arr(Restore)),
  commands: opt(arr(SlashCommand)),
});
export const GitState = obj({
  isGit: bool,
  branch: opt(str),
  upstream: opt(str),
  ahead: int,
  behind: int,
  dirty: bool,
  remote: opt(str),
  host: opt(lit('github', 'other')),
  gh: lit('ready', 'missing', 'signed-out'),
});
export const Branch = obj({ name: str, current: bool, remote: bool, at: time });
export const Commit = obj({ id: str, short: str, subject: str, at: time, author: str });
export const SavedPrompt = obj({ id, name: str, text: str, order: num, favorite: opt(bool) });
export const SearchHit = obj({ threadId: id, entryId: opt(id), title: str, snippet: str, at: time, saidBy: opt(lit('user', 'agent')), agentId: opt(str) });
export const ReviewFile = obj({
  path: str,
  status: lit('added', 'modified', 'deleted', 'renamed'),
  from: opt(str),
  add: int,
  del: int,
  binary: bool,
  viewed: bool,
  lines: int,
  staged: opt(lit('all', 'part')),
});
export const Review = obj({ threadId: id, base: str, files: arr(ReviewFile), truncated: bool, workedMs: opt(num) });
export const DiffLine = obj({ kind: lit('hunk', 'context', 'add', 'del'), old: opt(int), new: opt(int), text: str });
export const Usage = obj({
  resetTickets: opt(obj({ count: int, revision: str })),
  agentId: str,
  readable: bool,
  windows: arr(obj({ name: lit('5h', 'week', 'month'), usedPct: num, resetsAt: opt(time), model: opt(str), group: opt(str), groupModels: opt(arr(str)) })),
  readAt: opt(time),
  noLimits: opt(bool),
});
// settings (SETTINGS.md); round 9's archive rule (PROTOCOL-2.md, "Archive, tags and folders").
export const AutoArchive = tagged<P.AutoArchive>('when', { off: obj({ when: lit('off') }), whenDone: obj({ when: lit('whenDone') }), afterDays: obj({ when: lit('afterDays'), days: int }) });
export const Settings = obj({
  defaultAgent: opt(str),
  defaultModels: dict(str),
  defaultEfforts: dict(str),
  defaultAccess: access,
  defaultWorktree: bool,
  autoArchive: opt(AutoArchive), autoDone: opt(obj({ days: int, merged: bool })),
  machineName: opt(str),
  threadsUseLumen: opt(bool),
  keepAwake: opt(bool),
  defaultTheme: opt(str),
  threadsReach: opt(lit('off', 'ask', 'allowed')),
  reachComputers: opt(arr(id)),
  reachAlways: opt(arr(id)),
  nameThreads: opt(bool), utilityModels:opt(dict(str)),
  dictionary: opt(arr(obj({ word: str, sounds: opt(arr(str)) }))),
  helperAccess: opt(access),
  favourites: opt(obj({ models: opt(arr(obj({ agent: str, model: str }))), agents: opt(arr(str)) })),
  listOrders: opt(obj({ inbox: opt(arr(id)), threads: opt(arr(id)) })),
  threadFolders: opt(arr(obj({ id: str, name: str, icon: opt(str), picture: opt(str), threads: arr(id) }))),
});
export const About = obj({ version: str, protocol: int, os: lit('mac', 'windows', 'linux'), arch: str, hostName: str, startedAt: time, pid: int, dataDir: opt(str) });
// a terminal in a thread (PROTOCOL-2.md)
const isTrue: Check<true> = (v, p, c) => {
  if (v !== true) c.errors.push(`${p}: expected true or nothing, got ${JSON.stringify(v)}`);
};
export const Terminal = obj({ id, threadId: id, shell: str, cwd: str, cols: int, rows: int, startedAt: time, exit: opt(obj({ at: time, code: opt(int) })), script: opt(str) });
export const Cost = obj({ cpuMs: int, memBytes: int });
export const AcpAgent = obj({ id: str, name: opt(str), command: str, arguments: arr(str), env: arr(str), bot: opt(bool) });
// r11-more: another instance of an agent (AGENTSETUP.md, "Several of one agent").
export const AgentInstance = obj({ id: str, base: str, name: str, home: str, env: arr(str), program: opt(str) });
export const Snapshot = obj({
  seq: int,
  engine: EngineInfo,
  machines: arr(Machine),
  agents: arr(Agent),
  projects: arr(Project),
  threads: arr(ThreadShell),
  usage: arr(Usage),
  settings: opt(Settings),
  guest: opt(obj({ owner: str, threadId: opt(id) })),
});

export const Device = obj({
  threadId: opt(id),
  id,
  name: str,
  os: lit('android', 'ios', 'mac', 'windows', 'linux'),
  pairedAt: time,
  lastSeenAt: opt(time),
  online: bool,
  pq: opt(bool),
  pqSeen: opt(bool),
  pqRefusedAt: opt(time),
});
export const RelayState = obj({
  address: str,
  hostId: str,
  reach: lit('off', 'connecting', 'online', 'waiting'),
  problem: opt(lit('unreachable', 'not-a-relay', 'full', 'refused', 'replaced', 'timeout', 'no-ticket', 'not-included')),
  retryAt: opt(time),
  lumen: opt(bool),
});
export const RemoteState = obj({
  enabled: bool,
  port: opt(int),
  addresses: arr(str),
  devices: arr(Device),
  pairing: opt(obj({ link: str, expiresAt: time, guest: opt(bool), threadId: opt(id) })),
  relay: opt(RelayState),
  lumenRelay: opt(obj({ on: bool, ready: lit('yes', 'signed-out', 'not-built', 'not-included'), address: opt(str) })),
  // r24-tailscale (TAILSCALE.md)
  tailscale: opt(
    obj({
      on: bool,
      use: bool,
      name: opt(str),
      addresses: arr(str),
      how: lit('app', 'adapter'),
      exitNode: opt(obj({ name: opt(str), online: bool })),
      at: time,
    }),
  ),
  relayStage: opt(lit('name', 'connect', 'secure', 'relay', 'answer')),
  reachHint: opt(obj({ kind: lit('exit-node', 'vpn'), name: opt(str) })),
});

const empty = obj({});
// NOTIFY.md
const ALERT_KINDS = ['request', 'question', 'failure', 'review'] as const;
const quietHours = obj({ from: int, to: int });
/** Absent, null or a value: alerts.set's quiet, where null takes the hours away. */
const absentOrNull = <T>(inner: Check<T>): Check<T | null | undefined> => {
  const f = ((v, p, c) => {
    if (v !== undefined && v !== null) inner(v, p, c);
  }) as Check<T | null | undefined>;
  f.optional = true;
  return f;
};
export const Alert = obj({
  id,
  threadId: id,
  kind: lit(...ALERT_KINDS, 'finished', 'limit', 'note'),
  at: time,
  title: str,
  agentId: str,
  projectId: opt(id),
  pendingId: opt(id),
  tool: opt(lit('run', 'edit', 'write', 'read', 'fetch', 'other', 'plan', 'reach', 'computer')),
  command: opt(str),
  cwd: opt(str),
  path: opt(str),
  url: opt(str),
  detail: opt(str),
  exitCode: opt(int),
  files: opt(int),
  botId: opt(id),
  botName: opt(str),
  pct: opt(int),
  addon: opt(str),
});
export const AlertSettings = obj({ phoneIdleMinutes: opt(int), alwaysPhone: opt(bool), desktopActive: opt(bool), phoneMuted: opt(arr(str)), kinds: rec(ALERT_KINDS, bool), quiet: opt(quietHours), paused: bool });
const comment = obj({ path: str, line: int, side: lit('old', 'new'), text: str });
const hunk = obj({ index: int, header: str });

/** A project's memory (MEMORY.md) is checked in full by schema-memory.ts; here, as the MockEngine checks (not strict),
 *  any object passes. */
const memo = { params: empty, reply: empty };

// Updates (UPDATES.md): checked in full by schema-updates.ts, out of the first script (tests merge it in).

const RepoTarget = obj({ projectId: id, path: str });
const RepoSelection = obj({ path: str, fingerprint: str });
const ReposSendParams = obj({ id, agentId: id, model: str, primary: RepoTarget, linked: arr(RepoTarget), text: str });
const ReposReviewParams = obj({ pathsOnly: opt(bool), id, primary: RepoTarget, target: RepoTarget });
const ReposReviewReply = obj({ branch: str, head: str, files: arr(ReviewFile), truncated: bool });
const ReposLinesParams = obj({ id: id, primary: RepoTarget, target: RepoTarget, branch: str, head: str, path: str, from: int });
const ReposLinesReply = obj({ lines: arr(DiffLine), total: int, fingerprint: str });
const ReposCommitParams = obj({ id: id, primary: RepoTarget, target: RepoTarget, branch: str, head: str, files: arr(RepoSelection), message: str });

export const METHODS: Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }> = {
  hello: { params: obj({ token: str, client: obj({ name: str, version: str }) }), reply: obj({ engine: EngineInfo }) },
  sync: { params: empty, reply: Snapshot },
  'agents.refresh': { params: empty, reply: empty },
  'project.add': { params: obj({ path: str, name: opt(str), machineId: opt(id) }), reply: obj({ project: Project }) },
  'project.update': { params: obj({ id, name: opt(str), color: opt(str), order: opt(num), repo: opt(str) }), reply: empty },
  'project.remove': { params: obj({ id }), reply: empty },
  'project.icon': { params: obj({ id }), reply: obj({ mime: lit('image/png', 'image/svg+xml'), data: str, v: str }) },
  'project.iconSet': { params: obj({ id, path: opt(str), letter: opt(bool) }), reply: obj({ project: Project }) },
  'inbox.day': { params: empty, reply: obj({ start: time, done: int, failed: int, working: int, doneIds: opt(arr(id)) }) },
  'folder.rename': { params: obj({ projectId: id, name: str, to: str }), reply: obj({ count: int }) },
  'thread.create': {
    params: obj({ projectId: opt(id), agentId: str, model: opt(str), effort: opt(str), fast: opt(bool), access, text: str, worktree: opt(bool), base: opt(str), attachments: opt(arr(id)), machineId: opt(id), mentions: opt(arr(Mention)), promptSuggestion: opt(bool) }),
    reply: obj({ threadId: id }),
  },
  'thread.open': { params: obj({ id, limit: opt(int), compact: opt(bool) }), reply: ThreadDetail },
  'thread.close': { params: obj({ id }), reply: empty },
  'repos.send': { params: ReposSendParams, reply: empty },
  'repos.review': { params: ReposReviewParams, reply: ReposReviewReply },
  'repos.lines': { params: ReposLinesParams, reply: ReposLinesReply },
  'repos.commit': { params: ReposCommitParams, reply: obj({ commit: Commit }) },
  'thread.context': { params: obj({ id, action: lit('get', 'window', 'set', 'pause', 'resume', 'clear', 'compact'), objective: opt(str), window: opt(int) }), reply: obj({ resumable: bool, objective: opt(str), status: opt(str), window: opt(int) }) },
  'thread.send': { params: obj({ id, text: str, attachments: opt(arr(id)), at: opt(time), sendId: opt(str), mentions: opt(arr(Mention)), promptSuggestion: opt(bool) }), reply: obj({ queued: bool }) },
  'thread.stop': { params: obj({ id }), reply: empty },
  'thread.retry': { params: obj({ id }), reply: empty },
  'thread.update': {
    params: obj({
      id,
      title: opt(str),
      access: opt(access),
      agentId: opt(str),
      model: opt(str),
      effort: opt(str),
      fast: opt(bool),
      done: opt(bool),
      unread: opt(bool),
      snoozedUntil: opt(time),
      draft: opt(str),
      pinned: opt(bool),
      memory: opt(bool),
      archived: opt(bool),
      tags: opt(arr(str)),
      folder: opt(str),
      lumenTools: opt(bool),
    }),
    reply: empty,
  },
  'thread.unqueue': { params: obj({ id, queuedId: id, sendId: opt(str) }), reply: empty },
  'thread.delete': { params: obj({ id }), reply: empty },
  'pending.answer': {
    params: oneOf(
      obj({ id, decision: lit('allow', 'deny'), scope: opt(scope), note: opt(str), access: opt(access), sendId: opt(str), seen: opt(Pending) }),
      obj({ id, fileAnswers: arr(obj({ choiceIds: opt(arr(id)), text: opt(str) })), attachments: arr(id), fileCounts: arr(num) }),
      obj({ id, choiceId: opt(id), text: opt(str), answers: opt(arr(obj({ choiceIds: opt(arr(id)), text: opt(str) }))), skip: opt(bool) }),
      obj({ id, secret: opt(str), sendId: opt(str) }),
    ),
    reply: empty,
  },
  'review.get': { params: obj({ threadId: id }), reply: Review },
  'review.lines': {
    params: obj({ threadId: id, path: str, from: int, limit: int }),
    reply: obj({ lines: arr(DiffLine), total: int, staged: opt(arr(obj({ at: int, staged: lit('all', 'part') }))) }),
  },
  'review.viewed': { params: obj({ threadId: id, path: str, viewed: bool }), reply: empty },
  'review.send': { params: obj({ threadId: id, comments: arr(comment), note: opt(str) }), reply: empty },
  'review.revert': { params: obj({ threadId: id, path: str, hunk: opt(hunk) }), reply: obj({ restore: Restore }) },
  'review.stage': { params: obj({ threadId: id, path: str, hunk: opt(hunk), unstage: opt(bool) }), reply: empty },
  'usage.reset': { params: obj({ agentId: str, revision: str, idempotencyKey: str }), reply: empty },
  'usage.refresh': { params: empty, reply: empty },
  'alerts.get': { params: empty, reply: obj({ settings: AlertSettings }) },
  'alerts.set': {
    params: obj({ phoneIdleMinutes: opt(int), alwaysPhone: opt(bool), kinds: opt(obj({ request: opt(bool), question: opt(bool), failure: opt(bool), review: opt(bool) })), quiet: absentOrNull(quietHours), paused: opt(bool) }),
    reply: obj({ settings: AlertSettings }),
  },
  pair: {
    params: obj({ code: str, device: obj({ name: str, os: lit('android', 'ios', 'mac', 'windows', 'linux') }), client: obj({ name: str, version: str }) }),
    reply: obj({ token: str, deviceId: id, machineName: str, engine: EngineInfo }),
  },
  'remote.get': { params: empty, reply: RemoteState },
  'remote.set': { params: obj({ enabled: opt(bool), relay: opt(str) }), reply: RemoteState },
  'remote.pair.start': { params: empty, reply: RemoteState },
  'remote.pair.cancel': { params: empty, reply: RemoteState },
  'remote.relay.new': { params: empty, reply: RemoteState },
  'remote.lumenRelay': { params: obj({ on: bool }), reply: RemoteState },
  'remote.tailscale': { params: obj({ on: bool }), reply: RemoteState },
  'device.update': { params: obj({ id, name: str }), reply: empty },
  'device.remove': { params: obj({ id }), reply: empty },
  'device.leave': { params: empty, reply: empty },
  'device.tokenSaved': { params: empty, reply: empty },
  'thread.step': { params: obj({ id, entryId: id, stepId: id }), reply: Step },
  'thread.entries': { params: obj({ id, before: id, limit: int, compact: opt(bool) }), reply: obj({ entries: arr(Entry), more: bool }) },
  'thread.steer': { params: obj({ id, text: str, sendId: opt(str) }), reply: obj({ queued: bool }) },
  'thread.comment': { params: obj({ id, text: str }), reply: empty },
  'thread.requeue': { params: obj({ id, queuedId: id, text: opt(str), at: opt(time), to: opt(int), sendId: opt(str) }), reply: empty },
  'thread.sendNow': { params: obj({ id, queuedId: id, sendId: opt(str), stop: opt(bool) }), reply: obj({ queued: bool }) },
  'thread.fork': { params: obj({ id, entryId: opt(id) }), reply: obj({ threadId: id }) },
  'thread.editResend': { params: obj({ id, entryId: id, text: str, attachments: opt(arr(id)) }), reply: obj({ threadId: id }) },
  'thread.retryWith': { params: obj({ id, agentId: str, model: opt(str), effort: opt(str) }), reply: obj({ threadId: id }) },
  'thread.export': { params: obj({ id }), reply: obj({ markdown: str, filename: str }) },
  'attachment.begin': { params: obj({ name: str, mime: str, size: int }), reply: obj({ id }) },
  'attachment.chunk': { params: obj({ id, seq: int, data: str }), reply: empty },
  'attachment.end': { params: obj({ id }), reply: obj({ attachment: Attachment }) },
  'attachment.fromPath': { params: obj({ path: str }), reply: obj({ attachment: Attachment }) },
  'attachment.read': { params: obj({ id, from: int, limit: int }), reply: obj({ data: str, total: int }) },
  // Round 9, a file a reply points to: checked in full by schema-reply.ts, out of the first script (tests merge it in).
  'thread.file': memo,
  'files.list': memo,
  'files.read': memo,
  'files.write': memo,
  'files.open': memo,
  'paths.check': memo,
  'paths.open': memo,
  // Side chats, second opinions and gists: checked in full by schema-side.ts, out of the first script.
  'side.open': memo,
  'side.list': memo,
  'side.opinion': memo,
  'side.remove': memo,
  'thread.gist': memo,
  'files.search': { params: obj({ threadId: opt(id), projectId: opt(id), query: str, limit: int }), reply: obj({ paths: arr(str) }) },
  'prompts.list': { params: empty, reply: obj({ prompts: arr(SavedPrompt) }) },
  'prompts.put': { params: obj({ id: opt(id), name: str, text: str, order: opt(num), favorite: opt(bool) }), reply: obj({ prompt: SavedPrompt }) },
  'prompts.remove': { params: obj({ id }), reply: empty },
  search: { params: obj({ query: str, limit: int }), reply: obj({ hits: arr(SearchHit), away: opt(arr(str)) }) },
  'thread.undo': { params: obj({ id, entryId: opt(id) }), reply: obj({ restore: Restore }) },
  'thread.undoTurn': { params: obj({ id, entryId: opt(id) }), reply: obj({ branchId: id, turns: int, files: lit('restored', 'none', 'elsewhere'), restore: opt(Restore), draft: opt(str) }) },
  'thread.restore.undo': { params: obj({ id, restoreId: id }), reply: empty },
  'thread.isolate': { params: obj({ id, base: opt(str), carry: opt(bool) }), reply: empty },
  'thread.merge': { params: obj({ id }), reply: obj({ summary: str }) },
  'thread.discard': { params: obj({ id }), reply: empty },
  'git.state': { params: obj({ threadId: opt(id), projectId: opt(id) }), reply: GitState },
  'git.branches': { params: obj({ projectId: id }), reply: obj({ branches: arr(Branch) }) },
  'git.log': { params: obj({ threadId: id, limit: int }), reply: obj({ commits: arr(Commit) }) },
  'git.commit': { params: obj({ threadId: id, message: str, paths: opt(arr(str)), staged: opt(bool) }), reply: obj({ commit: Commit }) },
  'git.message': { params: obj({ threadId: id }), reply: obj({ message: str }) },
  'git.push': { params: obj({ threadId: id }), reply: empty },
  'git.pull': { params: obj({ projectId: id }), reply: empty },
  'pr.create': { params: obj({ threadId: id, title: str, body: str, base: opt(str), draft: opt(bool) }), reply: obj({ pr: PullRequest }) },
  'pr.refresh': { params: obj({ threadId: id }), reply: empty },
  'settings.get': { params: empty, reply: obj({ settings: Settings, about: About, acp: opt(arr(AcpAgent)), instances: opt(arr(AgentInstance)) }) },
  'settings.set': {
    params: obj({ defaultAgent: opt(str), defaultModels: opt(dict(str)), defaultEfforts: opt(dict(str)), defaultAccess: opt(access), defaultWorktree: opt(bool), autoArchive: opt(AutoArchive), autoDone: opt(obj({ days: int, merged: bool })), machineName: opt(str), threadsUseLumen: opt(bool), keepAwake: opt(bool), defaultTheme: opt(str), threadsReach: opt(lit('off', 'ask', 'allowed')), reachComputers: opt(arr(id)), reachAlways: opt(arr(id)), nameThreads: opt(bool), utilityModels:opt(dict(str)), dictionary: opt(arr(obj({ word: str, sounds: opt(arr(str)) }))), helperAccess: opt(lit('', 'plan', 'acceptEdits', 'auto', 'fullAccess')), favourites: opt(obj({ models: opt(arr(obj({ agent: str, model: str }))), agents: opt(arr(str)) })), listOrders: opt(obj({ inbox: opt(arr(id)), threads: opt(arr(id)) })), threadFolders: opt(arr(obj({ id: str, name: str, icon: opt(str), picture: opt(str), threads: arr(id) }))) }),
    reply: obj({ settings: Settings }),
  },
  'acp.put': { params: obj({ id: str, name: opt(str), command: str, arguments: opt(arr(str)), env: opt(dict(str)), bot: opt(bool) }), reply: obj({ agent: Agent }) },
  'acp.remove': { params: obj({ id: str }), reply: empty },
  'engine.cost': { params: obj({ appPid: opt(int) }), reply: obj({ engine: opt(Cost), app: opt(Cost) }) },
  'terminal.open': { params: obj({ threadId: id, cols: int, rows: int }), reply: obj({ terminal: Terminal }) },
  'terminal.list': { params: obj({ threadId: id }), reply: obj({ terminals: arr(Terminal) }) },
  'terminal.attach': { params: obj({ id }), reply: obj({ terminal: Terminal, data: str, offset: int }) },
  'terminal.detach': { params: obj({ id }), reply: empty },
  'terminal.write': { params: obj({ id, data: str }), reply: empty },
  'terminal.resize': { params: obj({ id, cols: int, rows: int }), reply: empty },
  'terminal.ack': { params: obj({ id, offset: int }), reply: empty },
  'terminal.clear': { params: obj({ id }), reply: empty },
  'terminal.close': { params: obj({ id }), reply: empty },
  // A project's memory (MEMORY.md): checked in full by schema-memory.ts, out of the first script (tests merge it in).
  'memory.get': memo,
  'memory.set': memo,
  'memory.put': memo,
  'memory.remove': memo,
  'memory.order': memo,
  'memory.offer': memo,
  // Push (PUSH.md): checked in full by schema-push.ts, out of the first script (tests merge it in).
  'push.register': memo,
  'push.unregister': memo,
  'push.get': memo,
  'push.devices': memo,
  // Live cards (LIVE.md, round 23): checked in full by schema-push.ts.
  'live.get': memo,
  // Answering from a notice (NOTIFY.md, round 9): checked by schema-notice.ts (tests merge it in).
  'pending.get': memo,
  // The account (ACCOUNT.md): checked in full by schema-account.ts, out of the first script (tests merge it in).
  'account.get': memo,
  'account.signin': memo,
  'account.signin.cancel': memo,
  'account.signout': memo,
  'account.delete': memo,
  'account.list': memo,
  'device.lab': {params:obj({action:str,target:opt(str),points:opt(arr(int)),apk:opt(id)}),reply:obj({devices:opt(arr(obj({target:str,name:str,control:bool}))),tools:opt(arr(str)),width:opt(int),height:opt(int),jpeg:opt(str)})},
  'machine.inspect': memo,
  'machine.queue': memo,
  'account.profile': memo,
  'account.business': memo,
  'account.refresh': memo,
  'account.ask': memo,
  'account.ask.cancel': memo,
  'account.answer': memo,
  'account.join.start': memo,
  'account.join.approve': memo,
  'account.join.signed': memo,
  'account.join.refuse': memo,
  'account.join.dismiss': memo,
  // The Preview pane (PREVIEW.md): checked in full by schema-preview.ts, out of the first script.
  'preview.set': memo,
  'preview.check': memo,
  'preview.open': memo,
  'preview.close': memo,
  'preview.fetch': memo,
  'preview.more': memo,
  'preview.ws.open': memo,
  'preview.ws.send': memo,
  'preview.ws.close': memo,
  'preview.watch': memo,
  // Lumen's tools (TOOLS.md): checked in full by schema-tools.ts, out of the first script.
  'preview.answer': memo,
  'mcp.revoke': memo,
  'mcp.attach': memo,
  'mcp.discover': memo,
  'mcp.apps': memo,
  'mcp.list': memo,
  'mcp.put': memo,
  'mcp.remove': memo,
  'mcp.check': memo,
  // Cloud (CLOUD.md): checked in full by schema-cloud.ts, out of the first script.
  'cloud.get': memo,
  'cloud.token': memo,
  'cloud.offers': memo,
  'cloud.create': memo,
  'cloud.power': memo,
  'cloud.delete': memo,
  'cloud.forget': memo,
  'cloud.retry': memo,
  'cloud.refresh': memo,
  'cloud.hostKey': memo,
  'cloud.setUp': memo,
  'cloud.signIn': memo,
  'cloud.subscription': memo,
  'machine.upkeep': memo,
  'machine.restart': memo,
  // Lumi and bots (BOTS.md): checked in full by schema-bots.ts, out of the first script (tests merge it in).
  'bots.get': memo,
  'bots.put': memo,
  'bots.remove': memo,
  'bots.pause': memo,
  'bot.send': memo,
  'bot.mention': memo,
  'bot.fresh': memo,
  'bot.activity': memo,
  // CHANNELS.md: checked in full by schema-channels.ts, out of the first script.
  'channel.lumi': memo,
  'channel.get': memo,
  'channel.put': memo,
  'channel.remove': memo,
  'hook.list': memo,
  'hook.create': memo,
  'hook.update': memo,
  'hook.remove': memo,
  'bot.repos': memo,
  'bot.search': memo,
  'bot.secret': memo,
  'bot.say': memo,
  'bot.call': memo,
  // The set (SET.md): checked in full by schema-set.ts, out of the first script (tests merge it in).
  'set.get': memo,
  'set.key': memo,
  'set.pqkey': memo,
  'set.join': memo,
  'set.routes': memo,
  'set.answer': memo,
  'set.folders': memo,
  'set.machine': memo,
  'remote.pair.guest': { params: obj({ threadId: opt(id) }), reply: RemoteState },
  'set.ask': memo,
  'set.history': memo,
  'update.get': memo,
  'update.set': memo,
  'update.check': memo,
  'update.apply': memo,
  'update.seen': memo,
  'update.report': memo,
  'update.download': memo,
  // Schedules (SCHEDULES.md): checked in full by schema-schedules.ts, out of the first script (tests merge it in).
  'schedule.list': memo,
  'schedule.create': memo,
  'schedule.update': memo,
  'schedule.pause': memo,
  'schedule.remove': memo,
  'schedule.runNow': memo,
  'schedule.runs': memo,
  'schedule.next': memo,
  // AGENTSETUP.md: checked in full by schema-setup.ts, out of the first script (tests merge it in).
  'agent.plan': memo,
  'agent.install': memo,
  'agent.update': memo,
  'agent.signIn': memo,
  'agent.input': memo,
  'agent.stop': memo,
  'agent.jobs': memo,
  'agent.autoUpdate': memo,
  'agent.checkLatest': memo,
  // PROJECTS.md: checked in full by schema-projects.ts, out of the first script.
  'project.home': memo,
  'project.homeSet': memo,
  'project.clone': memo,
  'project.make': memo,
  'project.jobs': memo,
  'project.jobStop': memo,
  'project.scripts': memo,
  'project.suggested': memo,
  'project.run': memo,
  'project.grants': memo,
  'project.grantRemove': memo,
  // Round 26: checked in full by schema-project-move.ts, out of the first script (tests merge it in).
  'project.fromThread': memo,
  'project.movePlan': memo,
  'project.move': memo,
  'project.receive': memo,
  'agent.path': memo,
  // Spend and budgets (PROTOCOL-2.md): checked in full by schema-spend.ts, out of the first script (tests merge it in).
  'spend.get': memo,
  // r11-more: checked in full by schema-instances.ts, out of the first script.
  'instance.put': memo,
  'instance.remove': memo,
  'programs.find': memo,
  // r13-agents: an agent's own environment values, checked in full by schema-instances.ts.
  'agent.env': memo,
  'agent.envSet': memo,
  // IMPORT.md: checked in full by schema-import.ts, out of the first script.
  'import.sources': memo,
  'import.plan': memo,
  'import.start': memo,
  'import.stop': memo,
  // THEMES.md: checked in full by schema-themes.ts, out of the first script (tests merge it in).
  'theme.list': memo,
  'theme.get': memo,
  'theme.save': memo,
  'theme.delete': memo,
  'theme.restore': memo,
  'theme.use': memo,
  'theme.report': memo,
  'theme.font': memo,
  'theme.icons': memo,
  // R24-PETS.md: checked in full by schema-pets.ts, out of the first script (tests merge it in).
  'pet.list': memo,
  'pet.save': memo,
  'pet.delete': memo,
  'pet.draw': memo,
  'spend.thread': memo,
  'spend.budget': memo,
  'spend.outside': memo,
  // GITHUB.md (round 9, lane github): checked in full by schema-github.ts, out of the first script.
  'git.branchList': memo,
  'git.switch': memo,
  'git.stashes': memo,
  'git.stash': memo,
  'git.history': memo,
  'git.show': memo,
  'git.showFile': memo,
  'git.conflicts': memo,
  'git.resolve': memo,
  'git.mergeEnd': memo,
  'gh.prs': memo,
  'gh.pr': memo,
  'gh.prFile': memo,
  'gh.prAct': memo,
  'gh.issues': memo,
  'gh.issue': memo,
  'gh.issueComment': memo,
  'gh.repo': memo,
  'gh.image': memo,
  'gh.peek': memo,
  'gh.status': memo,
  'gh.signIn': memo,
  'gh.signInCancel': memo,
  'gh.signOut': memo,
  'pr.watch': memo,
  // Round 28 (lane review): checked in full by schema-review.ts, out of the first script.
  'review.board': memo,
  'review.link': memo,
  // HEALTH.md: checked in full by schema-health.ts, out of the first script (tests merge it in).
  'health.get': memo,
  'health.check': memo,
  'health.repair': memo,
  'health.set': memo,
  'health.report': memo,
  'health.clearCrashes': memo,
  'backup.make': memo,
  'backup.look': memo,
  'backup.restore': memo,
  'backup.reset': memo,
  'backup.save': memo,
  'backup.import': memo,
  'engine.restart': memo,
  'cli.path': memo,
  // ADDONS.md: checked in full by schema-addons.ts (not in the first script)
  'addons.list': memo,
  'addon.manage': memo,
  'addon.keep': memo,
  'addon.files': memo,
  'addon.check': memo,
  'addon.install': memo,
  'addon.write': memo,
  'addon.allow': memo,
  'addon.enable': memo,
  'addon.revoke': memo,
  'addon.remove': memo,
  'addon.export': memo,
  'addon.secret': memo,
  'addon.call': memo,
  'addon.fetch': memo,
  'addon.storage': memo,
  'addon.post': memo,
  'addons.examples': memo,
  'addon.example': memo,
  'addon.threads': memo,
  'addon.thread': memo,
  // Round 26, lane boat: checked in full by schema-boat.ts (not in the first script).
  'addon.boat': memo,
  'addon.boat.activity': memo,
  'addon.boat.refresh': memo,
  'addon.boat.desktop': memo,
  'addon.boat.stop': memo,
  // r27-computer: checked in full by schema-computer.ts (not in the first script).
  'computer.get': memo,
  'computer.set': memo,
  'computer.stop': memo,
  'computer.perm': memo,
};

export const EVENTS: Record<P.EventName, Check<unknown>> = {
  shell: obj({ thread: ThreadShell }),
  'shell.gone': obj({ id }),
  project: obj({ project: Project }),
  'project.gone': obj({ id }),
  machines: obj({ machines: arr(Machine) }),
  agents: obj({ agents: arr(Agent) }),
  usage: obj({ usage: arr(Usage) }),
  alert: obj({ alert: Alert }),
  alerts: obj({ settings: AlertSettings }),
  entry: obj({ threadId: id, entry: Entry }),
  'prompt.suggestion': obj({ threadId: id, entryId: id, text: str }),
  'entry.text': obj({ threadId: id, entryId: id, append: str }),
  step: obj({ threadId: id, entryId: id, step: Step }),
  'step.output': obj({ threadId: id, entryId: id, stepId: id, lines: arr(str) }),
  plan: obj({ threadId: id, entryId: id, plan: arr(PlanRow), planAt: opt(int) }),
  pending: obj({ threadId: id, pending: Pending }),
  'pending.gone': obj({ threadId: id, id, outcome: lit('allowed', 'denied', 'answered', 'withdrawn') }),
  queue: obj({ threadId: id, queue: arr(QueuedMessage) }),
  review: obj({ threadId: id }),
  remote: obj({ remote: RemoteState }),
  'entries.reset': obj({ threadId: id }),
  prompts: obj({ prompts: arr(SavedPrompt) }),
  commands: obj({ threadId: id, commands: arr(SlashCommand) }),
  git: obj({ projectId: id, git: GitState }),
  settings: obj({ settings: Settings }),
  memory: empty,
  terminal: obj({ terminal: Terminal }),
  'terminal.gone': obj({ threadId: id, id }),
  'terminal.output': obj({ threadId: id, terminalId: id, data: str, offset: int, reset: opt(isTrue) }),
  push: empty,
  // LIVE.md (round 23): checked in full by schema-push.ts.
  live: empty,
  // r27-computer: checked in full by schema-computer.ts.
  computer: empty,
  // r29-review: checked in full by schema-review.ts.
  'review.board': empty,
  account: empty,
  'preview.ws.message': empty,
  'preview.ws.closed': empty,
  'preview.changed': empty,
  'preview.ask': empty,
  mcp: empty,
  cloud: empty,
  bot: empty,
  'bot.gone': obj({ id }),
  bots: empty,
  'bot.activity': empty,
  set: empty,
  update: empty,
  schedule: empty,
  'schedule.gone': empty,
  // CHANNELS.md
  channels: empty,
  hook: empty,
  'hook.gone': empty,
  'schedules.paused': empty,
  'agent.job': empty,
  spend: empty,
  github: empty,
  'health.did': empty,
  'project.job': empty,
  side: empty,
  'side.gone': obj({ threadId: id, id }),
  import: empty,
  theme: empty,
  'theme.gone': empty,
  pet: empty,
  'pet.gone': empty,
  'pet.drawn': empty,
  addons: empty,
  'addon.badge': empty,
  'addon.usage': empty,
  'addon.notify': empty,
  'addon.say': empty,
};

export const OBJECTS = {
  EngineInfo,
  Machine,
  Agent,
  Model,
  Project,
  ProjectIcon,
  Attention,
  ThreadShell,
  ThreadDetail,
  Entry,
  UserEntry,
  AgentEntry,
  NoticeEntry,
  Step,
  PlanRow,
  QueuedMessage,
  Pending,
  RequestPending,
  QuestionPending,
  Review,
  ReviewFile,
  DiffLine,
  Usage,
  Snapshot,
  Device,
  RemoteState,
  RelayState,
  Worktree,
  PullRequest,
  Attachment,
  Restore,
  SlashCommand,
  GitState,
  Branch,
  Commit,
  SavedPrompt,
  SearchHit,
  Settings,
  About,
  AcpAgent,
  Terminal,
  Alert,
  AlertSettings,
  AccessNotes,
  Spent,
} as const;

const errorBody = obj({ code: lit('bad-request', 'unauthorized', 'not-found', 'conflict', 'unavailable', 'internal'), message: str });
export const Frames = {
  request: obj({ id: int, method: str, params: (() => {}) as Check<unknown> }),
  replyOk: obj({ id: int, ok: (() => {}) as Check<unknown> }),
  replyErr: obj({ id: int, err: errorBody }),
  event: obj({ event: str, seq: int, data: (() => {}) as Check<unknown> }),
  engineFile: obj({ port: int, token: str, pid: int, version: str, protocol: int }),
};

export function check(chk: Check<unknown>, v: unknown, strict = false, path = '$'): string[] {
  const c: Ctx = { strict, errors: [] };
  chk(v, path, c);
  return c.errors;
}

// Compile-time: each check describes its hand-written type. If one drifts, this stops compiling.
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
type T<C> = Of<C>;
const sameShapes: {
  shell: Same<T<typeof ThreadShell>, P.ThreadShell>;
  agent: Same<T<typeof Agent>, P.Agent>;
  project: Same<T<typeof Project>, P.Project>;
  step: Same<T<typeof Step>, P.Step>;
  // offers (MEMORY.md) are checked by schema-memory.ts
  agentEntry: Same<T<typeof AgentEntry>, Omit<P.AgentEntry, 'offers'>>;
  request: Same<T<typeof RequestPending>, P.RequestPending>;
  question: Same<T<typeof QuestionPending>, P.QuestionPending>;
  review: Same<T<typeof Review>, P.Review>;
  diffLine: Same<T<typeof DiffLine>, P.DiffLine>;
  usage: Same<T<typeof Usage>, P.Usage>;
  machine: Same<T<typeof Machine>, P.Machine>;
  notice: Same<T<typeof NoticeEntry>, P.NoticeEntry>;
  device: Same<T<typeof Device>, P.Device>;
  remote: Same<T<typeof RemoteState>, P.RemoteState>;
  relay: Same<T<typeof RelayState>, P.RelayState>;
  detail: Same<T<typeof ThreadDetail>, P.ThreadDetail>;
  user: Same<T<typeof UserEntry>, P.UserEntry>;
  queued: Same<T<typeof QueuedMessage>, P.QueuedMessage>;
  git: Same<T<typeof GitState>, P.GitState>;
  hit: Same<T<typeof SearchHit>, P.SearchHit>;
  prompt: Same<T<typeof SavedPrompt>, P.SavedPrompt>;
  terminal: Same<T<typeof Terminal>, P.Terminal>;
} = {
  shell: true,
  agent: true,
  project: true,
  step: true,
  agentEntry: true,
  request: true,
  question: true,
  review: true,
  diffLine: true,
  usage: true,
  machine: true,
  notice: true,
  device: true,
  remote: true,
  relay: true,
  detail: true,
  user: true,
  queued: true,
  git: true,
  hit: true,
  prompt: true,
  terminal: true,
};
void sameShapes;
