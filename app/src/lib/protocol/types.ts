// The engine protocol, version 1, written by hand from Next/docs/PROTOCOL.md.
// The runtime checks in ./schema.ts must describe exactly these shapes; a type test there holds them together.
import type { BotChannels, ChannelKind, ChannelPut, Hook } from './types-channels';

// GITHUB.md (round 9, lane github)
import type { GithubEvent, GithubMethods, PrWatch } from './types-github';
// IMPORT.md (r14-import)
import type { ImportedFrom, ImportJob, ImportMethods } from './types-import';
import type { ThemeEvents, ThemeMethods } from './types-themes';
import type { PetEvents, PetMethods } from './types-pets';
import type { SpendOutside, SpendOutsideMethods } from './types-spend-outside';
import type { ProjectMoved, ProjectMoveMethods } from './types-project-move';
export type * from './types-project-move';
import type { AddonEvents, AddonMethods } from '../addons/types';
import type { BoatMethods } from './types-boat';
// r27-computer (COMPUTER.md)
import type { ComputerAsk, ComputerEvents, ComputerMethods } from './types-computer';
// Round 28 (lane review): the Review page's board.
import type { ReviewBoardEvents, ReviewBoardMethods } from './types-review';
export type * from './types-computer';
export type * from './types-import';
// r24-tailscale (TAILSCALE.md)
import type { PeerRoute, ReachHint, RelayStage, RouteInUse, RouteOrder, TailnetState } from './types-tailscale';
export type * from './types-tailscale';
// Round 26 (lane newthread): her starred models and agents.
import type { Favourites } from './types-favourites';
export type * from './types-favourites';
import type { ListOrders } from './types-lists';
export type * from './types-lists';
import type { ThreadFolder } from './types-folders';
export type * from './types-folders';
export type Id = string;
export type Time = number;

/** Lumen's access levels, with Lumen's ids. Shown as Plan, Auto-edit, Auto, Full access. */
export interface DiscordStyle {preset:string; custom:string; length:string; humor:string; emoji:string; remember:boolean; memory:string}
export type Access = 'plan' | 'acceptEdits' | 'auto' | 'fullAccess';
export const ACCESS_LEVELS: readonly Access[] = ['plan', 'acceptEdits', 'auto', 'fullAccess'];

export interface EngineInfo {
  version: string;
  protocol: 1;
  machineId: Id;
  features: string[];
  /** PROTOCOL.md "A held engine": its own files that are there and cannot be read. Left out when none. */
  held?: Held[];
  /** CRYPTO.md "Links": on a device's connection, whether it is post-quantum protected. Left out on a local one. */
  pq?: boolean;
}
/** PROTOCOL.md "A held engine": one file the engine holds rather than make again over it. */
export interface Held {
  part: 'set' | 'key' | 'certificate';
  file: string;
  why: string;
}

export interface Machine {
  id: Id;
  name: string;
  os: 'mac' | 'windows' | 'linux';
  distro?: string;
  online: boolean;
  self: boolean;
}

export type AccessBehaviour = 'asks' | 'reviewed' | 'sandboxed' | 'unasked' | 'unknown';
/** r11-more: 'not-here', the agent does not run on this computer's system (Muse on Windows). */
export type AgentProblem = 'not-signed-in' | 'too-old' | 'failed-to-start' | 'not-here';
export interface Model {
  fastTier?: string;
  id: string;
  name: string;
  /** AGENTS-A.md: who serves it, where an agent offers several providers' models (OpenCode's provider/model). */
  provider?: string;
  /** AGENTS-A.md: this model's own effort levels (OpenCode's variants); they replace Agent.efforts for it, and []
   *  says it has none. Left out: the agent's list. */
  efforts?: string[];
  /** r11-more: how it is paid for, where the engine can tell (OpenCode's): with a plan, per token through a key, or
   *  free. Left out: the agent's own way (a plan). The picker groups models by it. */
  paid?: ModelPaid;
}
export type ModelPaid = 'plan' | 'api' | 'free';

/** What an agent can do through Lumen (PROTOCOL-2.md). */
export type AgentAbility = 'steer' | 'images' | 'files' | 'fork' | 'effort' | 'plan' | 'commands' | 'tools';

export interface Agent {
  id: string;
  name: string;
  mark: string;
  installed: boolean;
  version?: string;
  problem?: AgentProblem;
  models: Model[];
  defaultModel?: string;
  efforts?: string[];
  access: Record<Access, AccessBehaviour>;
  /** PROTOCOL-2.md. An engine without round 2 leaves it out. */
  can?: AgentAbility[];
  /** problem 'not-signed-in': the command that signs in, to show. */
  signIn?: string;
  /** ICONS.md: a bot (Lumi and any made later) keeps a round face and the bot label; an agent has no picture. Left
   *  out for an agent and by an engine before it. */
  bot?: boolean;
  /** AGENTS-B.md (feature `access-notes`): words beside each access level the agent cannot be held to. */
  accessNotes?: AccessNotes;
  /** AGENTSETUP.md: when a reply found its sign-in had stopped working, while it was signed in before. */
  signedOutAt?: Time;
  /** r11-more (AGENTSETUP.md, "Several of one agent"): another instance of this agent; its id is `<base>~<name>`.
   *  Left out for the first instance. */
  base?: string;
  /** r12-settings (AGENTSETUP.md, "Each agent's plan"): its sign-in is being read for the first time (another instance
   *  just added or changed): neither signed in nor out is known yet. Left out once its look has ended. */
  checking?: boolean;
  /** r12-settings: the plan its account is on, as its own program reports it ("Claude Max", "ChatGPT Plus", OpenCode's
   *  providers). Left out where the program says none: never guessed. */
  plan?: string;
  /** r12-activity: another instance's tint, an index into the app's palette (ui/agent-tile.ts); kept with the
   *  instance. Left out for the first instance, whose tile is grey. */
  tint?: number;
  /** r13-agents (AGENTSETUP.md, "An agent's own environment values"): it is signed in with an API key, found in this
   *  variable: one of its own values (`own`), or this computer's environment. Left out where none is found. */
  apiKey?: AgentKey;
  /** r22-updates (AGENTSETUP.md, "Knowing there is an update"): the newest version known for it from its own published
   *  source (npm's registry for Claude Code, Codex, OpenCode and Pi). Left out when unknown: never guessed. */
  latest?: string;
  /** r22-updates: Lumen can update it on this computer. Left out when false (and by an engine before it): an agent
   *  without it is never listed under the update key. */
  canUpdate?: boolean;
  /** r22-updates: how, in words: "its own updater", "npm", "Homebrew", "winget", "its installer again". */
  updateWay?: string;
  /** r22-updates: it updates by itself between turns here (each instance its own). Left out when on: absent is on. */
  autoUpdate?: boolean;
}
/** r13-agents: the variable an agent's API key is in, and whether it is one of its own values. */
export interface AgentKey {
  name: string;
  own?: boolean;
}
/** r13-agents: one of an agent's own environment values; a secret's value is never sent back (`set`: one is kept). */
export interface AgentEnvValue {
  key: string;
  value?: string;
  secret?: boolean;
  set?: boolean;
}

/** AGENTS-B.md: what an agent really does at a level where it cannot be held to what the level means. */
export type AccessNotes = Partial<Record<Access, string>>;
/** AGENTS-B.md (feature `spent`): what one reply used, as its agent reported it. */
export interface Spent {
  input?: number;
  output?: number;
  cacheRead?: number;
  /** Round 9, lane spend: input tokens written to the model's cache (Claude Code says them). */
  cacheWrite?: number;
  costUsd?: number;
}

export interface Project {
  id: Id;
  name: string;
  path: string;
  machineId: Id;
  color: string;
  order: number;
  isGit: boolean;
  branch?: string;
  working: number;
  /** ICONS.md: the project has an icon the engine found or was given; its bytes by project.icon. */
  icon?: ProjectIcon;
  /** ICONS.md: the person chose the letter; the engine looks for no icon until they ask it to again. */
  iconLetter?: boolean;
  /** GITHUB.md (SHELL-49): its GitHub repository, owner/name, where one was set. */
  repo?: string;
  /** PROJECTS.md: her scripts, in her order; left out when none. */
  scripts?: ProjectScript[];
  /** Round 26 (PROJECTS.md): it was moved to another computer of hers; its folder here is kept. */
  moved?: ProjectMoved;
}
/** ICONS.md. v changes whenever the icon's bytes do; from says how it came; name is the file it came from (inside the
 *  folder: its path there; a file picked from elsewhere: its name only). */
export interface ProjectIcon {
  v: string;
  from: 'found' | 'picked';
  name: string;
  /** r23-small (ICONS.md "Seen by itself"): a picked file inside the folder, read again when it changes. */
  inFolder?: boolean;
}

/** `addon`: an add-on's install card waits in the thread (ADDONS.md; `pendingId` the card's). */
export type AttentionKind = 'request' | 'question' | 'failure' | 'review' | 'working' | 'finished' | 'stopped' | 'none' | 'addon';
export interface Attention {
  kind: AttentionKind;
  at: Time;
  pendingId?: Id;
  detail?: string;
  /** request: what kind of thing it asks to do. */
  tool?: RequestTool;
  startedAt?: Time;
  exitCode?: number;
  /** request: the add-on that asks (ADDONS.md §1.4), by its name; never set for an agent's request. */
  addon?: string;
  /** r23-inbox: working: the kind of the step running now (`detail` is its command, path or title). */
  step?: StepKind;
}

export type RunState = 'idle' | 'working' | 'waiting' | 'failed';
export interface Change {
  files: number;
  add: number;
  del: number;
}

export interface ThreadShell {
  fastModels?: string[];
  id: Id;
  projectId?: Id;
  machineId: Id;
  title: string;
  agentId: string;
  model?: string;
  effort?: string;
  access: Access;
  branch?: string;
  createdAt: Time;
  updatedAt: Time;
  run: RunState;
  attention: Attention;
  unread: boolean;
  done: boolean;
  snoozedUntil?: Time;
  change?: Change;
  queued: number;
  // PROTOCOL-2.md; an engine without round 2 leaves pinned out.
  pinned?: boolean;
  /** The thread works in a worktree of its own. */
  worktree?: Worktree;
  forkedFrom?: { threadId: Id; entryId?: Id };
  pr?: PullRequest;
  /** Commits its branch has that its base lacks. */
  ahead?: number;
  // MEMORY.md
  /** The thread was switched not to take its project's memory. */
  memoryOff?: boolean;
  /** Notes the agent's session holds now; absent when it was given no memory. */
  memoryGiven?: number;
  /** Notes left out when it was last given the memory. */
  memoryLeft?: number;
  /** PREVIEW.md: the address its Preview pane shows and those its agent printed. */
  preview?: ThreadPreview;
  /** SCHEDULES.md: the schedule that started it. */
  scheduleId?: Id;
  /** HELPERS.md: its run only waits on the agent's own helpers. */
  waitingOn?: WaitingOn;
  /** HELPERS.md: its run has said nothing since then, long enough that it may be stuck. */
  quietSince?: Time;
  /** r16-opencode (feature `agent-wait`): what the agent's own program says the reply waits on (its provider busy and
   *  tried again), or that it has said nothing for a while; gone at its next word. */
  agentWait?: AgentWait;
  /** PROTOCOL-2.md, "Archive, tags and folders" (round 9): out of the Inbox, in the Threads list's Archived group. */
  archived?: boolean;
  /** Lower case, no '#'; absent when none. */
  tags?: string[];
  /** The folder of its project's list it is in. */
  folder?: string;
  /** PROTOCOL-2.md: how full the agent's context window is, in tokens, where the engine knows it. */
  context?: ContextFill;
  canCompact?: boolean;
  compacting?: boolean;
  compactWindow?: number;
  /** TOOLS.md: "Let this thread use Lumen", set for this thread; absent: `Settings.threadsUseLumen`. */
  lumenTools?: boolean;
  /** GITHUB.md: the pull request it watches. */
  prWatch?: PrWatch;
  /** PROTOCOL-2.md, "Undo This Turn": a branch Undo This Turn left, and when; it archives itself a week on. */
  undoneAt?: Time;
  /** PROTOCOL-2.md, "Side chats and second opinions": a side thread, and what it is beside. Never in the lists. */
  sideOf?: SideOf;
  /** IMPORT.md: it was brought in from another app. */
  imported?: ImportedFrom;
}
/** PROTOCOL-2.md: what a side chat or second opinion is beside; an opinion names the reply it reads. */
export interface SideOf {
  threadId: Id;
  kind: 'chat' | 'opinion' | 'helper' | 'reached' | 'name';
  entryId?: Id;
  /** r22-reach: for `reached`, the computer whose thread it is beside. */
  machineId?: Id;
}
/** HELPERS.md: what a turn only waits on. */
/** r16-opencode: what a working reply waits on, as its agent says (OpenCode's retry status), or a long silence. */
export interface AgentWait {
  since: Time;
  /** The agent is trying again: which try this is. */
  attempt?: number;
  /** When it tries again. */
  nextAt?: Time;
  /** The agent's own words for why. */
  message?: string;
  /** The model it waits on, by id. */
  model?: string;
}
export interface WaitingOn {
  agents?: number;
  commands?: number;
  watches?: number;
  /** The first command's line, or the first watch's words. */
  what?: string;
  since: Time;
}
/** How much of an agent's context window a thread's session holds, in tokens. */
export interface ContextFill {
  used: number;
  size: number;
}
export interface Worktree {
  path: string;
  branch: string;
  base: string;
  /** PROJECTS.md: its own port, given to its scripts and terminals as PORT and LUMEN_PORT. */
  port?: number;
}
export type PrState = 'open' | 'draft' | 'merged' | 'closed';
export type PrChecks = 'none' | 'pending' | 'passing' | 'failing';
export interface PullRequest {
  number: number;
  url: string;
  state: PrState;
  checks: PrChecks;
}
export interface Attachment {
  id: Id;
  name: string;
  mime: string;
  size: number;
  kind: 'image' | 'file';
}

export interface UserEntry {
  via?: ChannelKind;
  type: 'user';
  id: Id;
  at: Time;
  text: string;
  attachments?: Attachment[];
  /** The files as they were just before this message ran. */
  checkpoint?: Id;
  /** r17-steer: when the working agent took this message into its reply (Send now, the steer key). */
  steered?: Time;
  /** r17-steer: true while the agent has it in its input and has not read it yet (Claude Code in a tool call of its
   *  own reads it at the call's end); `steered` then becomes when it was read. */
  unread?: boolean;
  /** r20-mentions: the models and projects it named with "@" (a project's `reach` set by the engine). */
  mentions?: Mention[];
}

/** r20-mentions (PROTOCOL-2.md, "Mentioning a model or a project"): a model answers as a helper; a project is read. */
export interface Mention {
  kind: 'model' | 'project';
  agentId?: string;
  model?: string;
  projectId?: Id;
  /** The words shown for it in the message, without the "@". */
  label?: string;
  /** Set by the engine on the stored message: the project is read here, on another computer (named only), or gone. */
  reach?: 'read' | 'away' | 'gone';
}

/** 'agent': a sub-agent the agent started; its title is its name, its detail its task. */
export type StepKind = 'read' | 'edit' | 'write' | 'run' | 'search' | 'fetch' | 'think' | 'tool' | 'agent';
export type StepState = 'running' | 'ok' | 'failed' | 'denied' | 'stopped';
export interface Step {
  id: Id;
  kind: StepKind;
  state: StepState;
  startedAt: Time;
  ms?: number;
  title?: string;
  path?: string;
  add?: number;
  del?: number;
  command?: string;
  cwd?: string;
  exitCode?: number;
  output?: string[];
  detailEntry?: Id;
  detail?: string;
  /** A step taken by a sub-agent: the id of its 'agent' step. */
  parent?: Id;
  // HELPERS.md: the agent's own helpers, and an edit's own change.
  /** One of the agent's own helpers working apart from the turn: a sub-agent in the background, a command it left
   *  running, a watch. Its state follows the helper. */
  background?: boolean;
  /** A helper that watches something rather than runs to an end. */
  watch?: boolean;
  /** What a finished sub-agent found, or what a finished background command said of its end; a thought's whole
   *  thinking (round 17), its first words being its detail. */
  answer?: string;
  /** Why a helper was stopped before it finished. */
  why?: string;
  /** An edit's or a write's own change, at most 400 lines. */
  diff?: DiffLine[];
  /** Lines of the change left out of `diff`. */
  diffMore?: number;
  /** r17-subagents: what a finished sub-agent used, as its agent said with its hand-back. */
  used?: HelperUsed;
  /** r19-spawn: a helper agent Lumen started beside this thread for its agent (`spawn_agent`): its side thread. */
  thread?: Id;
  /** r22-reach (REACH.md): an agent this thread's agent started on another computer of hers, shown as a card. */
  remote?: StepRemote;
  /** Round 24 (lane reply): how much of its reply's `text` had been written when this step joined it, in UTF-16 code
   *  units (a string's length here), so the reply is drawn in the order it happened. Top-level steps only; none on a
   *  reply kept before it. */
  textAt?: number;
  /** Parent reply and UTF-16 position when a helper returned. No entryId while idle. */
  resultAt?: { at: Time; entryId?: Id; textAt: number; steps: number };
  /** r27-steer (Sam's 98): words this reply's agent told one of its helpers while it worked (`steer_helper`): the
   *  helper's thread id; `title` the helper's name, `detail` the words. One quiet line under the helper. */
  told?: string;
}

/** r22-reach (REACH.md): how an agent started on another computer stands. */
export type RemoteRun = 'starting' | 'working' | 'asks' | 'finished' | 'failed' | 'stopped' | 'offline';
export interface StepRemote {
  machineId: Id;
  computer: string;
  threadId: Id;
  agentId: string;
  model?: string;
  level: Access;
  state: RemoteRun;
  at: Time;
  since: Time;
  /** The step it is on, its last words, or why it failed: one line. */
  last?: string;
  /** What waits on her there; answered here with pending.answer (passed on). */
  pending?: { id: Id; tool: RequestTool; what: string };
}
/** r22-reach: what a reach request asks (R1). */
export type ReachAction = 'read' | 'send' | 'start';
export interface ReachAsk {
  action: ReachAction;
  machineId: Id;
  computer: string;
  online: boolean;
  via?: string;
  os?: 'mac' | 'windows' | 'linux';
  agentId?: string;
  agentName?: string;
  model?: string;
  project?: string;
  level?: Access;
  words?: string;
  threadTitle?: string;
}
export type ReachMode = 'off' | 'ask' | 'allowed';
export type BotReach = 'off' | 'read' | 'full';

/** r17-subagents: a sub-agent's own totals, each only where its agent gave it. */
export interface HelperUsed {
  tokens?: number;
  toolUses?: number;
  ms?: number;
  /** The tools it used, by their agent's own names (`mcp__lumen__theme`). */
  tools?: string[];
}

export interface PlanRow {
  text: string;
  state: 'todo' | 'doing' | 'done';
}

export interface Failure {
  message: string;
  exitCode?: number;
  log?: string[];
}
/** Round 9, lane cards (THREAD-08): what kind a failure is, where the engine can tell. */
export type FailureKind = 'not-installed' | 'signed-out' | 'offline' | 'limit';

export type AgentEntryState = 'working' | 'done' | 'stopped' | 'failed';
export interface AgentEntry {
  type: 'agent';
  id: Id;
  at: Time;
  agentId: string;
  model?: string;
  /** r12-activity: the effort the reply ran at, where the thread chose one (left out for the agent's own). */
  effort?: string;
  state: AgentEntryState;
  text: string;
  steps: Step[];
  plan?: PlanRow[];
  /** Round 24 (lane reply): how much of `text` had been written when the plan first came (UTF-16 units, as
   *  `Step.textAt`), so it is drawn where it began. */
  planAt?: number;
  workedMs?: number;
  failure?: Failure;
  /** MEMORY.md: notes the agent offered at the end of the reply. */
  offers?: MemoryOffer[];
  /** AGENTS-B.md: what this reply used, where its agent reports it (Cursor, OpenCode, Antigravity, Muse). */
  spent?: Spent;
  /** state failed: what kind of failure, where the engine can tell (THREAD-08). */
  failureKind?: FailureKind;
  /** failureKind limit: when the limit resets. */
  resetsAt?: Time;
  /** r16-answer: this part of the reply ended where the person answered its question or sent a message into it; the
   *  reply goes on in the next agent entry, after her words. */
  goesOn?: boolean;
}

export type AccessApplies = 'now' | 'held' | 'next';

export type NoticeKind =
  | 'stopped'
  /** ADDONS.md: a message an add-on posted (`threads: write`); never the agent's input. */
  | 'addon-note'
  /** r17-terms: a comment written in the thread (a guest's, or the owner's own); it never reaches an agent. */
  | 'comment'
  | 'access-changed'
  /** PROTOCOL.md "Access while a reply works": the engine stopped a reply it held to a lower level. */
  | 'access-held'
  | 'agent-changed'
  | 'retried'
  | 'engine-restarted'
  | 'restored'
  | 'restore-undone'
  | 'worktree-made'
  | 'merged'
  | 'discarded'
  | 'committed'
  | 'pushed'
  | 'pr-opened'
  // BOTS.md
  | 'bot-note'
  | 'bot-watch'
  // review.revert: detail the path, restoreId the restore that undoes it
  | 'reverted'
  // PROTOCOL-2.md "Spend and budgets": a turn not started at a spent budget; detail says which and how to raise it
  | 'budget-stopped'
  // GITHUB.md: a watched pull request changed (detail what), one merged (detail its number), a branch switched to
  | 'pr-watch'
  | 'pr-merged'
  | 'switched'
  // Undo This Turn: detail the branch that keeps the turns, restoreId the files' restore
  | 'turn-undone'
  // PROJECTS.md: a worktree's setup ran (detail its name), failed (its exit code, "stopped", or why), was held ("plan")
  | 'setup-ran'
  | 'setup-failed'
  | 'setup-held'
  // r12-activity: the agent stays and its model changed (fromModel, model), or its effort (fromEffort, effort)
  | 'model-changed'
  | 'effort-changed'
  // IMPORT.md: an imported thread's first entry; detail the app's id
  | 'imported'
  // R25-WAKE.md: Lumen told the thread's agent how helpers it started stand (helpers); the reply below is its answer.
  // Not her message. detail: the same in one plain sentence.
  | 'context' | 'agent-question'
  | 'helpers-told';
export interface NoticeEntry {
  type: 'notice';
  id: Id;
  at: Time;
  notice: NoticeKind;
  relatedThread?: Id;
  relatedEntry?: Id;
  contextAt?: [number, number];
  access?: Access;
  /** access-changed while a reply works: when the change reaches it (PROTOCOL.md "Access while a reply works"). */
  applies?: AccessApplies;
  agentId?: string;
  /** A branch, a commit's short id, a pull request's number. */
  detail?: string;
  /** restored, restore-undone: the Restore it is about. */
  restoreId?: Id;
  /** BOTS.md: bot-note (a bot's answer in a thread), bot-watch (a line in a bot's chat). */
  bot?: BotNote;
  /** r12-activity: what the change came from, where the engine knew it (left out on notices written before). */
  fromAgentId?: string;
  fromModel?: string;
  /** agent-changed, model-changed: the model now. */
  model?: string;
  fromAccess?: Access;
  fromEffort?: string;
  effort?: string;
  /** r17-terms: a `comment` notice's words and who wrote them. */
  comment?: CommentNote;
  /** ADDONS.md: an `addon-note` notice's add-on and words. */
  addon?: import('../addons/types').AddonNote;
  /** R25-WAKE.md: a `helpers-told` notice's helpers, in the order they ended. */
  helpers?: HelperTold[];
  /** r26-helpers (C6): a `helpers-told` notice starts a wake turn, a turn of its own: the files' checkpoint before it. */
  checkpoint?: string;
}

/** R25-WAKE.md: how a helper stood when Lumen told its thread's agent. */
export type HelperOutcome = 'finished' | 'failed' | 'stopped' | 'waiting';
/** R25-WAKE.md: one helper in a `helpers-told` notice: its card's name, agent and model, how it stood, its side thread
 *  here (or its thread on the other computer, `computer` set). */
export interface HelperTold {
  name: string;
  agentId?: string;
  model?: string;
  outcome: HelperOutcome;
  threadId?: Id;
  computer?: string;
}

/** r17-terms: a comment in a thread. `from` is the device that wrote it; `guest` a guest's (SET.md, "A guest"). */
export interface CommentNote {
  text: string;
  from?: string;
  guest?: boolean;
}
/** r17-terms: a guest's connection: whose agents they are ("the owner of Sam's Mac"). */
export interface GuestView {
  threadId?: Id;
  owner: string;
}

export type Entry = UserEntry | AgentEntry | NoticeEntry;

/** A queued message. `at` is when it was queued; Send Later's time is `sendAt`. */
export interface QueuedMessage {
  id: Id;
  at: Time;
  text: string;
  /** Send Later: not before this time. */
  sendAt?: Time;
  attachments?: Attachment[];
  mentions?: Mention[];
}

/** r22-reach: `computer` (always, for that computer) and `read` (reading only) are a reach request's. */
export type Scope = 'once' | 'thread' | 'project' | 'computer' | 'read';
export type RequestTool = 'run' | 'edit' | 'write' | 'read' | 'fetch' | 'other' | 'plan' | 'reach' | 'computer';

export interface RequestPending {
  type: 'request';
  id: Id;
  threadId: Id;
  at: Time;
  tool: RequestTool;
  title?: string;
  command?: string;
  cwd?: string;
  path?: string;
  url?: string;
  reason?: string;
  scopes: Scope[];
  /** plan: the plan the agent asks to build, in Markdown (THREAD-05). */
  plan?: string;
  /** edit, write: the change itself (THREAD-07), at most 400 lines. */
  diff?: DiffLine[];
  /** Lines of the change left out of diff. */
  diffMore?: number;
  /** ADDONS.md §1.4: an add-on's command (its name), not the agent's. */
  addon?: string;
  /** r22-reach: `tool: reach`, what the agent asks to do on another computer. */
  reach?: ReachAsk;
  /** r27-computer: `tool: computer`, the app the agent asks to use. */
  computer?: ComputerAsk;
  /** r26-helpers: what Always (this thread or the project) covers beyond this request, by `tool`: run, the command's
   *  program and subcommand ("npm test"); edit, write, read, the folder; fetch, the site; other, the tool's name.
   *  Absent: Always covers only this exact request. */
  always?: string;
}

export interface Choice {
  id: Id;
  title: string;
  detail?: string;
}
export interface QuestionPending {
  type: 'question';
  id: Id;
  threadId: Id;
  at: Time;
  text: string;
  choices: Choice[];
  allowText: boolean;
  /** Choose any that apply (THREAD-06). */
  multi?: boolean;
  /** A short name for the question, as a chip when several are asked. */
  header?: string;
  /** Asked with others at once: the others, answered together. */
  more?: QuestionPart[];
}
export interface QuestionPart {
  text: string;
  choices: Choice[];
  allowText: boolean;
  multi?: boolean;
  header?: string;
}
/** THREAD-52: an agent asks for a secret; the value never passes through the conversation. */
export interface SecretPending {
  type: 'secret';
  id: Id;
  threadId: Id;
  at: Time;
  name: string;
  purpose?: string;
  delivery: 'agent' | 'env-file';
  file?: string;
  ignored?: boolean;
}

/** ADDONS.md: an add-on's install card (`type: 'addon'`), drawn by lane manage's InstallCard. */
export type Pending = RequestPending | QuestionPending | SecretPending | import('../addons/types').AddonPending;

export interface ThreadDetail {
  shell: ThreadShell;
  entries: Entry[];
  pending: Pending[];
  queue: QueuedMessage[];
  draft?: string;
  // PROTOCOL-2.md; an engine without round 2 leaves them out.
  /** Older entries exist that were not sent. */
  more?: boolean;
  /** The newest 20. */
  restores?: Restore[];
  /** What "/" offers in this thread. */
  commands?: SlashCommand[];
}
export interface Restore {
  id: Id;
  at: Time;
  checkpoint: Id;
  entryId: Id;
  undone: boolean;
}
export interface SlashCommand {
  name: string;
  description?: string;
  source: 'agent' | 'lumen';
}
export interface GitState {
  isGit: boolean;
  /** Absent: detached. */
  branch?: string;
  upstream?: string;
  ahead: number;
  behind: number;
  dirty: boolean;
  remote?: string;
  host?: 'github' | 'other';
  gh: 'ready' | 'missing' | 'signed-out';
}
export interface Branch {
  name: string;
  current: boolean;
  remote: boolean;
  at: Time;
}
export interface Commit {
  id: string;
  short: string;
  subject: string;
  at: Time;
  author: string;
}
export interface SavedPrompt {
  id: Id;
  name: string;
  text: string;
  order: number;
  favorite?: boolean;
}
export interface SearchHit {
  threadId: Id;
  entryId?: Id;
  title: string;
  snippet: string;
  at: Time;
  /** Round 9: who said what an entry hit found. */
  saidBy?: 'user' | 'agent';
  agentId?: string;
}

export type FileStatus = 'added' | 'modified' | 'deleted' | 'renamed';
/** The Files panel (PROTOCOL-2.md, round 9): an entry of a folder. `link`: a link that leads outside the thread's
 *  folder or nowhere (never opened); `link: true` on a file or folder: a link that leads to it, inside. */
export interface FileEntry {
  name: string;
  kind: 'file' | 'folder' | 'link';
  size?: number;
  link?: boolean;
}
export interface FileEditor {
  id: string;
  name: string;
}
export interface FileRead {
  kind: 'text' | 'binary' | 'big';
  text?: string;
  size: number;
  version: string;
  path: string;
  editable: boolean;
}
export interface RepoTarget { projectId: Id; path: string }
export interface RepoSelection { path: string; fingerprint: string }
export interface ReposSendParams { id: Id; agentId: Id; model: string; primary: RepoTarget; linked: RepoTarget[]; text: string }
export interface ReposReviewParams { pathsOnly?: boolean; id: Id; primary: RepoTarget; target: RepoTarget }
export interface ReposReviewReply { branch: string; head: string; files: ReviewFile[]; truncated: boolean }
export interface ReposLinesParams { id: Id; primary: RepoTarget; target: RepoTarget; branch: string; head: string; path: string; from: number }
export interface ReposLinesReply { lines: DiffLine[]; total: number; fingerprint: string }
export interface ReposCommitParams { id: Id; primary: RepoTarget; target: RepoTarget; branch: string; head: string; files: RepoSelection[]; message: string }

export interface ReviewFile {
  path: string;
  status: FileStatus;
  from?: string;
  add: number;
  del: number;
  binary: boolean;
  viewed: boolean;
  lines: number;
  /** What of its change is in the index (`review-stage`); absent: none. */
  staged?: 'all' | 'part';
}
/** One hunk of a file's diff: its place among the file's hunks (0 the first) and its header line, as review.lines gave them. */
export interface ReviewHunk {
  index: number;
  header: string;
}
export interface Review {
  threadId: Id;
  base: string;
  files: ReviewFile[];
  truncated: boolean;
  /** How long the thread's agents worked, summed over its replies (polish 27); absent before any reply ended. */
  workedMs?: number;
}
export interface DiffLine {
  kind: 'hunk' | 'context' | 'add' | 'del';
  old?: number;
  new?: number;
  text: string;
}

export type UsageWindowName = '5h' | 'week' | 'month';
export interface UsageWindow {
  name: UsageWindowName;
  usedPct: number;
  resetsAt?: Time;
  /** The model a window counts for alone, in lower case ("opus"); absent for the agent's whole use. */
  model?: string;
  /** r18-agyuse: a limit a group of models shares (Antigravity's "Gemini Models"); `model` then holds the same name. */
  group?: string;
  /** r18-agyuse: the models in that group, as the agent names them. */
  groupModels?: string[];
}
export interface Usage {
  resetTickets?: { count: number; revision: string };
  agentId: string;
  readable: boolean;
  windows: UsageWindow[];
  /** When the engine last read these figures. */
  readAt?: Time;
  /** The agent reports no limits at all (an ACP agent). */
  noLimits?: boolean;
}

export interface Snapshot {
  seq: number;
  engine: EngineInfo;
  machines: Machine[];
  agents: Agent[];
  projects: Project[];
  threads: ThreadShell[];
  usage: Usage[];
  /** SETTINGS.md: absent from an engine without `settings`. */
  settings?: Settings;
  /** r17-terms: this connection is a guest's: it watches and comments; only the owner sends to agents. */
  guest?: GuestView;
}

// ---------- settings (SETTINGS.md) ----------

export interface Settings {
  /** Absent: the first agent installed and signed in. */
  defaultAgent?: string;
  /** By agent id. An agent missing here starts on its own default. */
  defaultModels: Record<string, string>;
  defaultEfforts: Record<string, string>;
  defaultAccess: Access;
  /** A new thread in a git project starts in a worktree of its own. */
  defaultWorktree: boolean;
  /** Round 9: when finished threads archive themselves; absent: never. */
  autoArchive?: AutoArchive;
  autoDone?: { days: number; merged: boolean };
  /** Absent: the computer's host name. */
  machineName?: string;
  /** TOOLS.md: "Let threads use Lumen", the default; absent: on. */
  threadsUseLumen?: boolean;
  /** PROTOCOL-2.md, "Keeping the computer awake": absent is on. */
  keepAwake?: boolean;
  /** THEMES.md: the computer's default theme; absent: Next (`lumen`). */
  defaultTheme?: string;
  /** r22-reach: "Reach your other computers"; absent: asks first. */
  threadsReach?: ReachMode;
  /** "Which computers": machine ids; absent: every computer. */
  reachComputers?: Id[];
  /** Allowed "Always" from a request. */
  reachAlways?: Id[];
  /** r23-inbox: "Name new threads"; absent is on. */
  nameThreads?: boolean;
  utilityModels?: Record<string,string>;
  /** r23-dictionary (feature `dictionary`): her own words for dictation; absent: none. */
  dictionary?: DictWord[];
  /** r26-helpers: the level every helper Lumen starts runs at; absent: the agent's ask (at its thread's level or
   *  below), else Full access when the thread is on Full access, else Auto. */
  helperAccess?: Access;
  /** Round 26 (feature `favourites`): her starred models and agents; absent: none. */
  favourites?: Favourites;
  /** Round 27 (feature `list-order`): her own order of the Inbox and Threads; absent: the usual order. */
  listOrders?: ListOrders;
  /** Round 28 (feature `thread-folders`): her folders of threads; absent: none. */
  threadFolders?: ThreadFolder[];
}
/** r23-dictionary: a word as it is written, and how it may sound when said ("co-decks" for Codex). */
export interface DictWord {
  word: string;
  sounds?: string[];
}
export interface About {
  version: string;
  protocol: number;
  os: 'mac' | 'windows' | 'linux';
  arch: string;
  hostName: string;
  startedAt: Time;
  pid: number;
  /** Local connections only. */
  dataDir?: string;
}
/** An ACP agent as acp-agents.json lists it; the environment's names only, never its values. */
/** `engine.cost`: CPU time a process has spent since it started (two readings give a share), and what it holds in RAM. */
export interface Cost {
  cpuMs: number;
  memBytes: number;
}
/** r11-more: another instance of an agent (`<base>~<name>`), as agent-instances.json keeps it. */
export interface AgentInstance {
  id: string;
  base: string;
  name: string;
  /** Its own config folder: where it keeps its sign-in and settings. */
  home: string;
  /** The variables that folder is given in (CLAUDE_CONFIG_DIR, CODEX_HOME, …). */
  env: string[];
  /** Its own program, where it is not its agent's. */
  program?: string;
}
export interface AcpAgent {
  id: string;
  name?: string;
  command: string;
  arguments: string[];
  env: string[];
  /** ICONS.md: listed in acp-agents.json as a bot. */
  bot?: boolean;
}
export interface SettingsSetParams {
  defaultAgent?: string;
  defaultModels?: Record<string, string>;
  defaultEfforts?: Record<string, string>;
  defaultAccess?: Access;
  defaultWorktree?: boolean;
  autoArchive?: AutoArchive;
  autoDone?: { days: number; merged: boolean };
  machineName?: string;
  threadsUseLumen?: boolean;
  keepAwake?: boolean;
  /** THEMES.md: a theme's id; "" is Next. */
  defaultTheme?: string;
  /** r22-reach */
  threadsReach?: ReachMode;
  /** [] is every computer. */
  reachComputers?: Id[];
  /** Keeps only the ids given. */
  reachAlways?: Id[];
  /** r23-inbox: "Name new threads"; absent is on. */
  nameThreads?: boolean;
  utilityModels?: Record<string,string>;
  /** r23-dictionary: her whole dictionary; [] empties it. */
  dictionary?: DictWord[];
  /** r26-helpers: the level helpers run at; "" takes it back to the rule. */
  helperAccess?: Access | '';
  /** Round 26: her whole list of stars; {} empties it. */
  favourites?: Favourites;
  /** Round 27: her whole order of both places; {} is the usual order. */
  listOrders?: ListOrders;
  /** Round 28: her whole list of folders; [] has none (their threads stay). */
  threadFolders?: ThreadFolder[];
}
/** PROTOCOL-2.md, "Archive, tags and folders": days 1 to 365. */
export type AutoArchive = { when: 'off' } | { when: 'whenDone' } | { when: 'afterDays'; days: number };

// ---------- other devices (REMOTE.md) ----------

export type DeviceOs = 'android' | 'ios' | 'mac' | 'windows' | 'linux';
export interface Device {
  threadId?: Id;
  id: Id;
  /** As the device named itself; the person may rename it. */
  name: string;
  os: DeviceOs;
  pairedAt: Time;
  /** The last time it was connected. */
  lastSeenAt?: Time;
  /** Connected now. */
  online: boolean;
  /** CRYPTO.md "Links": while connected, whether its connection is post-quantum protected. */
  pq?: boolean;
  /** It has connected post-quantum at least once: a classic connection from it is refused from then on. */
  pqSeen?: boolean;
  /** The last time a classic connection from it was refused for that reason. */
  pqRefusedAt?: Time;
}
export interface RemoteState {
  enabled: boolean;
  /** When enabled. */
  port?: number;
  /** "192.168.1.20:47611", when enabled. */
  addresses: string[];
  devices: Device[];
  /** While a code is waiting. */
  pairing?: { link: string; expiresAt: Time; guest?: boolean; threadId?: Id };
  /** When a relay address is set (RELAY.md): where it is and whether the engine reaches it. */
  relay?: RelayState;
  /** JOIN.md: Lumen's relay, which comes with signing in to the account. Absent from an engine before it. */
  lumenRelay?: LumenRelay;
  /** r24-tailscale (TAILSCALE.md): this computer on a tailnet. Absent when no Tailscale is seen here. */
  tailscale?: TailnetState;
  /** r24-tailscale: the relay is waiting: where its last try stopped. */
  relayStage?: RelayStage;
  /** r24-tailscale: the relay is waiting and something on this computer most likely stops it. */
  reachHint?: ReachHint;
}
/** JOIN.md: the Lumen Relay switch, and whether Lumen's relay can be used now (signed in, signed out, or none in this
 *  build). */
export interface LumenRelay {
  on: boolean;
  /** not-included: the account doesn't include Lumen's relay (it comes with Lumen Pro). */
  ready: 'yes' | 'signed-out' | 'not-built' | 'not-included';
  address?: string;
}
/** off: the remote listener is off, so no connection to the relay is kept. */
export type RelayReach = 'off' | 'connecting' | 'online' | 'waiting';
export type RelayProblem = 'unreachable' | 'not-a-relay' | 'full' | 'refused' | 'replaced' | 'timeout' | 'no-ticket' | 'not-included';
export interface RelayState {
  /** As the pairing link's r= writes it: "relay.example", "relay.example:8443" or "ws://127.0.0.1:47640". */
  address: string;
  /** This computer's host id at the relay (the link's h=). */
  hostId: string;
  reach: RelayReach;
  /** waiting: why the last try ended. */
  problem?: RelayProblem;
  /** waiting: when the next try is. */
  retryAt?: Time;
  /** JOIN.md: this is Lumen's relay, in use because she is signed in (not an address she typed). */
  lumen?: boolean;
}

// ---------- methods ----------

export interface ReviewComment {
  path: string;
  line: number;
  side: 'old' | 'new';
  text: string;
}

export type Decision = 'allow' | 'deny';
export interface AnswerRequestParams {
  id: Id;
  decision: Decision;
  scope?: Scope;
  /** Deny: what the agent should do instead. */
  note?: string;
  /** Allow: the thread moves to this level first (a plan approved to build, Full access). */
  access?: Access;
}
export interface QuestionAnswer {
  choiceIds?: Id[];
  text?: string;
  /** REMOTE.md "Once only" (round 9): the outbox's id for this answer; done once. */
  sendId?: string;
  /** REMOTE.md: an Allow that waited on a phone carries the request as it was shown; the engine allows only that one. */
  seen?: Pending;
}
export interface AnswerQuestionParams {
  fileAnswers?: QuestionAnswer[];
  attachments?: Id[];
  fileCounts?: number[];
  id: Id;
  choiceId?: Id;
  text?: string;
  /** One for each question of the card: the first, then `more`. */
  answers?: QuestionAnswer[];
  /** Left to the agent's judgment. */
  skip?: boolean;
}
export interface AnswerSecretParams {
  id: Id;
  /** Absent or empty: Don't share. */
  secret?: string;
  sendId?: string;
}

export interface ThreadUpdateParams {
  fast?: boolean;
  id: Id;
  title?: string;
  access?: Access;
  agentId?: string;
  model?: string;
  effort?: string;
  done?: boolean;
  unread?: boolean;
  /** 0 wakes it. */
  snoozedUntil?: Time;
  draft?: string;
  pinned?: boolean;
  /** MEMORY.md: false switches the thread off its project's memory. */
  memory?: boolean;
  /** Round 9: `conflict` while its agent works or waits. */
  archived?: boolean;
  /** The whole list. */
  tags?: string[];
  /** "" takes it out of its folder. */
  folder?: string;
  /** TOOLS.md: "Let this thread use Lumen". */
  lumenTools?: boolean;
}

type Empty = Record<string, never>;

/** PROTOCOL-2.md, "The day's tallies" (POLISH.md 20): since `start`, the engine's computer's own local midnight,
 *  how many threads the person marked done and how many failed; and how many have an agent writing now. Counted on
 *  read. Feature `inbox-day`. */
export interface DayTally {
  start: Time;
  done: number;
  failed: number;
  working: number;
  /** Round 9: the threads `done` counts, newest done first; the Inbox's "Done today" lists these. */
  doneIds?: Id[];
}

/** Every method: its params and its reply. */
export interface Methods extends GithubMethods, ImportMethods, ThemeMethods, AddonMethods, PetMethods, ProjectMoveMethods, BoatMethods, ComputerMethods, ReviewBoardMethods, SpendOutsideMethods {
  hello: { params: { token: string; client: { name: string; version: string } }; reply: { engine: EngineInfo } };
  sync: { params: Empty; reply: Snapshot };
  'agents.refresh': { params: Empty; reply: Empty };
  'project.add': { params: { path: string; name?: string; machineId?: Id }; reply: { project: Project } };
  'project.update': { params: { id: Id; name?: string; color?: string; order?: number; repo?: string }; reply: Empty };
  'project.remove': { params: { id: Id }; reply: Empty };
  /** ICONS.md: a project's icon's bytes (base64), its type and version. */
  'project.icon': { params: { id: Id }; reply: { mime: string; data: string; v: string } };
  /** ICONS.md: path picks that file; letter goes back to the letter; neither looks in the folder again. */
  'project.iconSet': { params: { id: Id; path?: string; letter?: boolean }; reply: { project: Project } };
  /** PROTOCOL-2.md: the day's tallies, for inbox zero (POLISH.md 20). */
  'inbox.day': { params: Empty; reply: DayTally };
  /** Round 9: every thread of the project in folder `name` goes to `to` ("" out of it). */
  'folder.rename': { params: { projectId: Id; name: string; to: string }; reply: { count: number } };
  'thread.create': {
    params: { projectId?: Id; agentId: string; model?: string; effort?: string; fast?: boolean; access: Access; text: string; worktree?: boolean; base?: string; attachments?: Id[]; machineId?: Id; mentions?: Mention[]; promptSuggestion?: boolean };
    reply: { threadId: Id };
  };
  'thread.open': { params: { id: Id; limit?: number; compact?: boolean }; reply: ThreadDetail };
  'thread.close': { params: { id: Id }; reply: Empty };
  'repos.send': { params: ReposSendParams; reply: Empty };
  'repos.review': { params: ReposReviewParams; reply: ReposReviewReply };
  'repos.lines': { params: ReposLinesParams; reply: ReposLinesReply };
  'repos.commit': { params: ReposCommitParams; reply: { commit: Commit } };
  'thread.context': { params: { id: Id; action: 'get' | 'window' | 'set' | 'pause' | 'resume' | 'clear' | 'compact'; objective?: string; window?: number }; reply: { resumable: boolean; objective?: string; status?: string; window?: number } };
  'thread.send': { params: { id: Id; text: string; attachments?: Id[]; at?: Time; sendId?: string; mentions?: Mention[]; promptSuggestion?: boolean }; reply: { queued: boolean } };
  'thread.stop': { params: { id: Id }; reply: Empty };
  'thread.retry': { params: { id: Id }; reply: Empty };
  'thread.update': { params: ThreadUpdateParams; reply: Empty };
  'thread.unqueue': { params: { id: Id; queuedId: Id; sendId?: string }; reply: Empty };
  'thread.delete': { params: { id: Id }; reply: Empty };
  'pending.answer': { params: AnswerRequestParams | AnswerQuestionParams | AnswerSecretParams; reply: Empty };
  'review.get': { params: { threadId: Id }; reply: Review };
  'review.lines': {
    params: { threadId: Id; path: string; from: number; limit: number };
    /** staged (review-stage): what of each hunk on the page is in the index, by the hunk line's place in `lines`. */
    reply: { lines: DiffLine[]; total: number; staged?: { at: number; staged: 'all' | 'part' }[] };
  };
  'review.viewed': { params: { threadId: Id; path: string; viewed: boolean }; reply: Empty };
  'review.send': { params: { threadId: Id; comments: ReviewComment[]; note?: string }; reply: Empty };
  // Revert and stage from the review (PROTOCOL.md, round 9)
  'review.revert': { params: { threadId: Id; path: string; hunk?: ReviewHunk }; reply: { restore: Restore } };
  'review.stage': { params: { threadId: Id; path: string; hunk?: ReviewHunk; unstage?: boolean }; reply: Empty };
  'usage.reset': { params: { agentId: string; revision: string; idempotencyKey: string }; reply: Empty };
  'usage.refresh': { params: Empty; reply: Empty };
  // notifications (NOTIFY.md)
  'alerts.get': { params: Empty; reply: { settings: AlertSettings } };
  'alerts.set': { params: AlertsSetParams; reply: { settings: AlertSettings } };
  // other devices (REMOTE.md). Local only, except pair (a device's first request) and device.leave (a device).
  pair: {
    params: { code: string; device: { name: string; os: DeviceOs }; client: { name: string; version: string } };
    reply: { token: string; deviceId: Id; machineName: string; engine: EngineInfo };
  };
  'remote.get': { params: Empty; reply: RemoteState };
  'remote.set': { params: { enabled?: boolean; relay?: string }; reply: RemoteState };
  'remote.pair.start': { params: Empty; reply: RemoteState };
  'remote.pair.cancel': { params: Empty; reply: RemoteState };
  'remote.relay.new': { params: Empty; reply: RemoteState };
  'remote.lumenRelay': { params: { on: boolean }; reply: RemoteState };
  'remote.tailscale': { params: { on: boolean }; reply: RemoteState };
  'device.update': { params: { id: Id; name: string }; reply: Empty };
  'device.remove': { params: { id: Id }; reply: Empty };
  'device.leave': { params: Empty; reply: Empty };
  /** CRYPTO.md "Links": a device kept the token hello's reply carried; the old one dies. */
  'device.tokenSaved': { params: Empty; reply: Empty };
  // round 2 (PROTOCOL-2.md)
  'thread.step': { params: { id: Id; entryId: Id; stepId: Id }; reply: Step };
  'thread.entries': { params: { id: Id; before: Id; limit: number; compact?: boolean }; reply: { entries: Entry[]; more: boolean } };
  'thread.steer': { params: { id: Id; text: string; sendId?: string }; reply: { queued: boolean } };
  /** r17-terms: a comment in the thread, which never reaches an agent. */
  'thread.comment': { params: { id: Id; text: string }; reply: Empty };
  /** at: 0 makes it wait only for the agent. */
  'thread.requeue': { params: { id: Id; queuedId: Id; text?: string; at?: Time; to?: number; sendId?: string }; reply: Empty };
  'thread.sendNow': { params: { id: Id; queuedId: Id; sendId?: string; stop?: boolean }; reply: { queued: boolean } };
  'thread.fork': { params: { id: Id; entryId?: Id }; reply: { threadId: Id } };
  'thread.editResend': { params: { id: Id; entryId: Id; text: string; attachments?: Id[] }; reply: { threadId: Id } };
  'thread.retryWith': { params: { id: Id; agentId: string; model?: string; effort?: string }; reply: { threadId: Id } };
  'thread.export': { params: { id: Id }; reply: { markdown: string; filename: string } };
  'attachment.begin': { params: { name: string; mime: string; size: number }; reply: { id: Id } };
  'attachment.chunk': { params: { id: Id; seq: number; data: string }; reply: Empty };
  'attachment.end': { params: { id: Id }; reply: { attachment: Attachment } };
  'attachment.fromPath': { params: { path: string }; reply: { attachment: Attachment } };
  'attachment.read': { params: { id: Id; from: number; limit: number }; reply: { data: string; total: number } };
  /** PROTOCOL-2.md, "A file a reply points to" (round 9): a picture or a model from inside the thread's folders. */
  'thread.file': { params: { threadId: Id; path: string; from: number; limit: number }; reply: { data: string; total: number; mime: string; name: string; path: string } };
  'files.search': { params: { threadId?: Id; projectId?: Id; query: string; limit: number }; reply: { paths: string[] } };
  // The Files panel (PROTOCOL-2.md, round 9): the thread's own folder, a folder at a time; paths relative to it.
  'files.list': { params: { threadId: Id; dir: string; from?: number }; reply: { entries: FileEntry[]; total: number; root: string; editors?: FileEditor[] } };
  'files.read': { params: { threadId: Id; path: string }; reply: FileRead };
  'files.write': { params: { threadId: Id; path: string; text: string; version?: string }; reply: { version: string } };
  'files.open': { params: { threadId: Id; path: string; how: 'app' | 'reveal' | 'editor'; editor?: string }; reply: Empty };
  // Round 16 (lane ghlinks): paths a reply names, which are there (one call a message), and one opened by the computer's
  // own app. `kind: 'none'` for one not there or (to a device) outside the thread's folder; `rel` its place inside it.
  'paths.check': { params: { threadId: Id; paths: string[] }; reply: { paths: { path: string; kind: 'file' | 'folder' | 'program' | 'none'; rel?: string; text?: boolean }[] } };
  'paths.open': { params: { threadId: Id; path: string; how: 'reveal' | 'app' | 'run' }; reply: Empty };
  // Side chats, second opinions and gists (PROTOCOL-2.md, round 9)
  'side.open': { params: { threadId: Id; fresh?: boolean }; reply: { side: ThreadShell } };
  'side.list': { params: { threadId: Id }; reply: { sides: ThreadShell[] } };
  'side.opinion': { params: { threadId: Id; entryId?: Id; agentId?: string; model?: string }; reply: { side: ThreadShell } };
  'side.remove': { params: { id: Id }; reply: Empty };
  'thread.gist': { params: { id: Id; public?: boolean }; reply: { url: string; public: boolean; updated?: boolean } };
  'prompts.list': { params: Empty; reply: { prompts: SavedPrompt[] } };
  'prompts.put': { params: { id?: Id; name: string; text: string; order?: number; favorite?: boolean }; reply: { prompt: SavedPrompt } };
  'prompts.remove': { params: { id: Id }; reply: Empty };
  /** away (REMOTE.md, round 9): the set's other computers that could not be asked, by name. */
  search: { params: { query: string; limit: number }; reply: { hits: SearchHit[]; away?: string[] } };
  'thread.undo': { params: { id: Id; entryId?: Id }; reply: { restore: Restore } };
  'thread.undoTurn': { params: { id: Id; entryId?: Id }; reply: UndoTurnReply };
  'thread.restore.undo': { params: { id: Id; restoreId: Id }; reply: Empty };
  'thread.isolate': { params: { id: Id; base?: string; carry?: boolean }; reply: Empty };
  'thread.merge': { params: { id: Id }; reply: { summary: string } };
  'thread.discard': { params: { id: Id }; reply: Empty };
  'git.state': { params: { threadId?: Id; projectId?: Id }; reply: GitState };
  'git.branches': { params: { projectId: Id }; reply: { branches: Branch[] } };
  'git.log': { params: { threadId: Id; limit: number }; reply: { commits: Commit[] } };
  'git.commit': { params: { threadId: Id; message: string; paths?: string[]; staged?: boolean }; reply: { commit: Commit } };
  'git.message': { params: { threadId: Id }; reply: { message: string } };
  'git.push': { params: { threadId: Id }; reply: Empty };
  'git.pull': { params: { projectId: Id }; reply: Empty };
  'pr.create': { params: { threadId: Id; title: string; body: string; base?: string; draft?: boolean }; reply: { pr: PullRequest } };
  'pr.refresh': { params: { threadId: Id }; reply: Empty };
  // settings (SETTINGS.md); acp.put and acp.remove are local only
  'settings.get': { params: Empty; reply: { settings: Settings; about: About; acp?: AcpAgent[]; instances?: AgentInstance[] } };
  'settings.set': { params: SettingsSetParams; reply: { settings: Settings } };
  'acp.put': { params: { id: string; name?: string; command: string; arguments?: string[]; env?: Record<string, string>; bot?: boolean }; reply: { agent: Agent } };
  'acp.remove': { params: { id: string }; reply: Empty };
  // r11-more (AGENTSETUP.md, "Several of one agent"): local connections only.
  'instance.put': { params: { id?: string; base?: string; name: string; home?: string; program?: string }; reply: { instance: AgentInstance; agent: Agent } };
  'instance.remove': { params: { id: string }; reply: Empty };
  'programs.find': { params: { names: string[] }; reply: { found: string[] } };
  // r13-agents: an agent's own environment values (feature `agent-env`); a secret is kept by the system's keystore, or
  // where a computer has none in a file of the engine's own that only its user can read (`store`).
  'agent.env': { params: { agentId: string }; reply: { agentId: string; values: AgentEnvValue[]; store: 'keystore' | 'file' } };
  'agent.envSet': { params: { agentId: string; values: AgentEnvValue[] }; reply: { agentId: string; values: AgentEnvValue[]; store: 'keystore' | 'file' } };
  // what a process costs now (round 5, PROTOCOL-2.md): appPid is read on a local connection only
  'engine.cost': { params: { appPid?: number }; reply: { engine?: Cost; app?: Cost } };
  // a terminal in a thread (PROTOCOL-2.md)
  'terminal.open': { params: { threadId: Id; cols: number; rows: number }; reply: { terminal: Terminal } };
  'terminal.list': { params: { threadId: Id }; reply: { terminals: Terminal[] } };
  'terminal.attach': { params: { id: Id }; reply: { terminal: Terminal; data: string; offset: number } };
  'terminal.detach': { params: { id: Id }; reply: Empty };
  'terminal.write': { params: { id: Id; data: string }; reply: Empty };
  'terminal.resize': { params: { id: Id; cols: number; rows: number }; reply: Empty };
  'terminal.ack': { params: { id: Id; offset: number }; reply: Empty };
  'terminal.clear': { params: { id: Id }; reply: Empty };
  'terminal.close': { params: { id: Id }; reply: Empty };
  // a project's memory (MEMORY.md)
  'memory.get': { params: { projectId: Id }; reply: { memory: ProjectMemory } };
  'memory.set': { params: { projectId: Id; on: boolean }; reply: { memory: ProjectMemory } };
  'memory.put': { params: { projectId: Id; id?: Id; text?: string; on?: boolean; threadId?: Id }; reply: { note: MemoryNote } };
  'memory.remove': { params: { projectId: Id; id: Id }; reply: Empty };
  'memory.order': { params: { projectId: Id; ids: Id[] }; reply: Empty };
  'memory.offer': { params: { threadId: Id; entryId: Id; offerId: Id; save: boolean; text?: string }; reply: { note?: MemoryNote } };
  // push to a phone whose app is closed (PUSH.md): register, unregister and get from a device; devices local only
  'push.register': { params: { service: PushService; token: string; key: string; live?: boolean }; reply: PushMine };
  'push.unregister': { params: Empty; reply: PushMine };
  'push.get': { params: Empty; reply: PushMine };
  'push.devices': { params: Empty; reply: PushState };
  // live cards on a phone (LIVE.md, round 23): this computer's live set
  'live.get': { params: Empty; reply: LiveSet };
  // answering from a notice (NOTIFY.md, round 9): a request or question that waits, read without opening its thread
  'pending.get': { params: { id: Id }; reply: { pending: Pending } };
  // the account (ACCOUNT.md): every reply is the account's state
  'account.get': { params: Empty; reply: AccountState };
  'account.signin': { params: { service?: string }; reply: AccountState };
  'account.signin.cancel': { params: Empty; reply: AccountState };
  'account.signout': { params: { everywhere?: boolean }; reply: AccountState };
  'account.delete': { params: Empty; reply: AccountState };
  'account.list': { params: { listed: boolean }; reply: AccountState };
  'device.lab': {params:{action:string;target?:string;points?:number[];apk?:string};reply:{devices?:{target:string;name:string;control:boolean}[];tools?:string[];width?:number;height?:number;jpeg?:string}};
  'machine.inspect': { params: {machineId:Id; check?:boolean}; reply: import('../fleet/model').Snapshot };
  'machine.queue': { params: import('../fleet/model').Request; reply: import('../fleet/model').Queue };
  'account.profile': { params: { since: number; outside?: boolean; command: import('../account/profile').Command }; reply: import('../account/profile').Snapshot };
  'account.business': { params: { since: number; command: import('../business/model').Command }; reply: import('../business/model').Snapshot };
  'account.refresh': { params: Empty; reply: AccountState };
  'account.ask': { params: { entryId: string }; reply: AccountState };
  'account.ask.cancel': { params: Empty; reply: AccountState };
  'account.answer': { params: { id: string; show: boolean }; reply: AccountState };
  'account.join.start': { params: { id: string }; reply: AccountState };
  'account.join.approve': { params: { id: string; digits: string }; reply: AccountState };
  'account.join.signed': { params: { id: string; sig: string; pqsig?: string }; reply: AccountState };
  'account.join.refuse': { params: { id: string }; reply: AccountState };
  'account.join.dismiss': { params: { id: string }; reply: AccountState };
  // the Preview pane (PREVIEW.md): set and check from any connection; the forward's methods are the device shell's
  'preview.set': { params: { threadId: Id; url: string | null }; reply: { preview: ThreadPreview } };
  'preview.check': { params: { threadId: Id; url?: string }; reply: PreviewCheck };
  'preview.open': { params: { threadId: Id }; reply: { forwardId: Id; origin?: string; check: PreviewCheck } };
  'preview.close': { params: { id: Id }; reply: Empty };
  'preview.fetch': { params: { forwardId: Id; method: string; path: string; headers: [string, string][]; body?: string }; reply: { status: number; headers: [string, string][]; body: string; more?: Id } };
  'preview.more': { params: { id: Id }; reply: { body: string; more?: Id } };
  'preview.ws.open': { params: { forwardId: Id; path: string; protocols?: string[]; headers: [string, string][] }; reply: { socketId: Id; protocol?: string } };
  'preview.ws.send': { params: { socketId: Id; text?: string; data?: string }; reply: Empty };
  'preview.ws.close': { params: { socketId: Id }; reply: Empty };
  'preview.watch': { params: { threadId: Id; on: boolean }; reply: Empty };
  // Lumen's tools (TOOLS.md): a pane's answer to an agent's Preview tool, and her own MCP servers
  'preview.answer': { params: PreviewAnswer; reply: Empty };
  'mcp.revoke': { params: { id: Id }; reply: Empty };
  'mcp.attach': { params: { id: Id; threadId: Id; attached: boolean }; reply: Empty };
  'mcp.discover': { params: { skill?: Id }; reply: McpDiscovery };
  'mcp.apps': { params: { threadId: Id; id?: Id; tool?: string; arguments?: string }; reply: McpAppsReply };
  'mcp.list': { params: Empty; reply: { servers: McpServer[]; keystore: boolean; icons?: McpServerIcons[]; states?: McpServerState[] } };
  'mcp.put': { params: McpServerPut; reply: { server: McpServer } };
  'mcp.remove': { params: { id: Id }; reply: Empty };
  /** Round 23 settings (feature `mcp-state`): ask one of her servers again now. */
  'mcp.check': { params: { id: Id }; reply: Empty };
  // Cloud (CLOUD.md): her cloud servers, a member's, always this computer's; a machine's restarts, by machineId
  'cloud.get': { params: Empty; reply: CloudState };
  'cloud.token': { params: { provider: CloudProvider; token: string }; reply: CloudState };
  'cloud.offers': { params: { provider: CloudProvider; place?: string }; reply: CloudOffers };
  'cloud.signIn': { params: { provider: CloudProvider; tenant?: string }; reply: { address: string } };
  'cloud.subscription': { params: { provider: CloudProvider; id: string }; reply: CloudState };
  'cloud.create': { params: { provider: CloudProvider; size: string; place: string; /** Round 26: her name for it; absent, Lumen gives one. */ name?: string }; reply: { server: CloudServer } };
  'cloud.power': { params: { id: Id; on: boolean }; reply: CloudState };
  'cloud.delete': { params: { id?: Id; provider?: CloudProvider; providerId?: string }; reply: CloudState };
  'cloud.forget': { params: { id: Id }; reply: CloudState };
  'cloud.retry': { params: { id: Id }; reply: { server: CloudServer } };
  // Round 22: her own machines (CLOUD.md, "Her own machines")
  'cloud.refresh': { params: Empty; reply: CloudState };
  'cloud.hostKey': { params: { provider: CloudProvider; providerId: string; address?: string; port?: number }; reply: CloudHostKey };
  'cloud.setUp': { params: CloudSetUpParams; reply: { server: CloudServer; command?: string; until?: Time } };
  'machine.upkeep': { params: { machineId?: Id }; reply: MachineUpkeep };
  'machine.restart': { params: { machineId?: Id; stops: number }; reply: Empty };
  // Lumi and bots (BOTS.md)
  /** peek: read only; Lumi is not made by it. */
  'bots.get': { params: { peek?: boolean }; reply: BotsState };
  'bots.put': { params: BotPut; reply: { bot: Bot } };
  'bots.remove': { params: { id: Id }; reply: Empty };
  'bots.pause': { params: { paused: boolean }; reply: BotsState };
  'bot.send': { params: { id: Id; text: string; attachments?: Id[] }; reply: BotSendReply };
  'bot.mention': { params: { aside?: Id; botId: Id; threadId: Id; text: string }; reply: BotSendReply };
  'bot.fresh': { params: { id: Id }; reply: { bot: Bot } };
  'bot.activity': { params: { id: Id; before?: Time; limit: number }; reply: { activity: BotActivity[]; more: boolean } };
  /** Round 9: words in a bot's conversations and memory; every bot's without id. */
  'bot.search': { params: { id?: Id; query: string; limit?: number }; reply: { hits: BotSearchHit[] } };
  /** Round 9: the person's answer to a job's request_secret; no value: declined. */
  'bot.secret': { params: { id: Id; askId: Id; value?: string }; reply: Empty };
  /** Round 9, lane voice (BOTS.md, "Talking with a bot out loud"): said out loud in a call; its job answers for the ear. */
  'bot.say': { params: { id: Id; text: string }; reply: BotSendReply };
  /** She hung up: one `call` line in the bot's chat. */
  'bot.call': { params: { id: Id; since: Time }; reply: Empty };
  // the set of her devices and computers (SET.md)
  'set.get': { params: Empty; reply: SetState };
  'set.key': { params: { key: string }; reply: Empty };
  /** R20-PQ-IDS: a member phone's ML-DSA-65 key into the set; its shell calls it, never the page (CRYPTO.md). */
  'set.pqkey': { params: { key: string; statement?: PqKeyStatement }; reply: { statement?: PqKeyStatement } };
  'set.join': { params: { link: string }; reply: SetState };
  'set.routes': { params: { machineId: Id; routes: string[]; order?: RouteOrder }; reply: SetState };
  'set.answer': { params: { id: Id; allow: boolean }; reply: Empty };
  'set.folders': { params: { machineId?: Id; path?: string }; reply: SetFolders };
  'set.machine': { params: { machineId: Id; refreshAgent?: string }; reply: { agents: Agent[]; defaultAgent?: string; /** R22: it can't be reached; its list as it last said. */ cached?: boolean; seenAt?: Time } };
  'remote.pair.guest': { params: { threadId?: Id }; reply: RemoteState };
  'set.ask': { params: { addresses: string[]; fingerprint: string; relay?: { address: string; hostId: string } }; reply: SetState };
  'set.history': { params: Empty; reply: SetHistoryReply };
  // updates (UPDATES.md): update.get for every connection; the rest local only
  'update.get': { params: Empty; reply: UpdateState };
  'update.set': { params: { channel?: UpdateChannel; auto?: boolean; first?: boolean; restart?: boolean }; reply: UpdateState };
  'update.check': { params: Empty; reply: UpdateState };
  'update.apply': { params: Empty; reply: UpdateState };
  'update.seen': { params: Empty; reply: UpdateState };
  'update.report': { params: { build: number; phase: UpdatePhase; error?: string }; reply: UpdateState };
  'update.download': { params: { format: string }; reply: UpdateDownload };
  // schedules (SCHEDULES.md)
  'schedule.list': { params: Empty; reply: { schedules: Schedule[]; paused: boolean } };
  'schedule.create': { params: ScheduleParams; reply: { schedule: Schedule; hookUrl?: string } };
  'schedule.update': { params: ScheduleUpdateParams; reply: { schedule: Schedule; hookUrl?: string } };
  'schedule.pause': { params: { id?: Id; paused: boolean }; reply: Empty };
  'schedule.remove': { params: { id: Id }; reply: Empty };
  'schedule.runNow': { params: { id: Id }; reply: { run: ScheduleRun } };
  'schedule.runs': { params: { id: Id; limit?: number }; reply: { runs: ScheduleRun[] } };
  'schedule.next': { params: { when: ScheduleWhen; count?: number }; reply: { next: Time[] } };
  // CHANNELS.md: a bot on Telegram, Discord and Slack; webhooks; a bot's repositories
  'channel.lumi': {
    params: { botId: Id; op: 'local' | 'get' | 'start' | 'confirm' | 'add' | 'remove' | 'default' | 'unlink' | 'access' | 'deliver' | 'decline' | 'autoReports' | 'style'; style?: DiscordStyle; autoReports?: boolean; destination?: {machineId: Id; threadId?: Id; projectId?: Id; agentId?: string; title?: string; access: Access}; threadId?: Id; id?: string; nonce?: string; access?: Access };
    reply: { styles?: {id:Id;style:DiscordStyle}[]; autoReports?: Id[]; threadId?: Id; reports?: {suggested?: Id; nonce: string; botId: Id; request: string; report: string}[]; receipt?: string; linked?: boolean; code?: string; name?: string; id?: string; owner?: string; nonce?: string; bots: {id: Id; name: string; access: Access}[] };
  };
  'channel.get': { params: { botId: Id }; reply: BotChannels };
  'channel.put': { params: ChannelPut; reply: BotChannels };
  'channel.remove': { params: { botId: Id; kind: ChannelKind }; reply: BotChannels };
  'hook.list': { params: Empty; reply: { hooks: Hook[]; address?: string } };
  'hook.create': { params: { name: string; botId: Id; text: string; access?: Access; perHour?: number }; reply: { hook: Hook; url?: string } };
  'hook.update': { params: { id: Id; name?: string; text?: string; access?: Access; on?: boolean; perHour?: number; newAddress?: boolean }; reply: { hook: Hook; url?: string } };
  'hook.remove': { params: { id: Id }; reply: Empty };
  'bot.repos': { params: { id: Id; repos?: Id[] }; reply: { repos: Id[]; prefix: string } };
  // AGENTSETUP.md
  'agent.plan': { params: { agentId: string }; reply: AgentPlan };
  'agent.install': { params: { agentId: string; way?: string }; reply: { job: AgentJob } };
  'agent.update': { params: { agentId: string }; reply: { job: AgentJob } };
  'agent.signIn': { params: { agentId: string; way?: string }; reply: { job: AgentJob } };
  'agent.input': { params: { id: Id; text: string }; reply: Empty };
  'agent.stop': { params: { id: Id }; reply: Empty };
  'agent.jobs': { params: Empty; reply: { jobs: AgentJob[] } };
  'agent.path': { params: { agentId: string; path: string | null }; reply: AgentPlan };
  /** r22-updates: whether this agent (`id`, an instance's own) updates by itself between turns here. */
  'agent.autoUpdate': { params: { id: string; on: boolean }; reply: Empty };
  /** r22-updates: look for the newest versions now; the `agents` event carries what is found. */
  'agent.checkLatest': { params: Empty; reply: Empty };
  // spend and budgets (PROTOCOL-2.md, round 9 lane spend)
  'spend.get': { params: Empty; reply: SpendReport };
  'spend.thread': { params: { threadId: Id }; reply: ThreadSpend };
  'spend.budget': { params: { projectId?: Id; usd: number; unit?: BudgetUnit; tokens?: number }; reply: { budgets: Budget[] } };
  // HEALTH.md
  'health.get': { params: Empty; reply: HealthState };
  'health.check': { params: Empty; reply: HealthRun };
  'health.repair': { params: Empty; reply: HealthRun };
  'health.set': { params: { selfRepair: boolean }; reply: HealthState };
  'health.report': { params: { log?: boolean; paths?: boolean; names?: boolean }; reply: HealthReport };
  'health.clearCrashes': { params: Empty; reply: HealthState };
  'backup.make': { params: Empty; reply: BackupInfo };
  'backup.look': { params: { id: string }; reply: BackupLook };
  'backup.restore': { params: { id: string }; reply: Empty };
  'backup.reset': { params: { sure: boolean }; reply: Empty };
  'backup.save': { params: { id: string; folder: string }; reply: { path: string } };
  'backup.import': { params: { path: string }; reply: BackupInfo };
  'engine.restart': { params: Empty; reply: Empty };
  'cli.path': { params: { on: boolean }; reply: CliState };
  // PROJECTS.md (each also takes machineId for another computer of the set)
  'project.home': { params: { machineId?: Id }; reply: ProjectsHome };
  'project.homeSet': { params: { folder: string; machineId?: Id }; reply: ProjectsHome };
  'project.clone': { params: { source: string; name?: string; parent?: string; machineId?: Id }; reply: { job: ProjectJob } };
  'project.make': { params: { name: string; parent?: string; machineId?: Id }; reply: { project: Project } };
  'project.jobs': { params: { machineId?: Id }; reply: { jobs: ProjectJob[] } };
  'project.jobStop': { params: { id: Id; machineId?: Id }; reply: Empty };
  'project.scripts': { params: { id: Id; scripts: ProjectScript[] }; reply: { project: Project } };
  'project.suggested': { params: { id: Id }; reply: { scripts: ProjectScript[] } };
  'project.run': { params: { threadId: Id; name: string; cols: number; rows: number }; reply: { terminal: Terminal } };
  'project.grants': { params: { id: Id }; reply: { grants: ProjectGrant[] } };
  'project.grantRemove': { params: { id: Id; tool: RequestTool; key: string }; reply: Empty };
}
export type Method = keyof Methods;
export type Params<M extends Method> = Methods[M]['params'];
export type Reply<M extends Method> = Methods[M]['reply'];

// ---------- events ----------

export type PendingOutcome = 'allowed' | 'denied' | 'answered' | 'withdrawn';

export interface Events extends ThemeEvents, AddonEvents, PetEvents, ComputerEvents, ReviewBoardEvents {
  shell: { thread: ThreadShell };
  'shell.gone': { id: Id };
  project: { project: Project };
  'project.gone': { id: Id };
  machines: { machines: Machine[] };
  agents: { agents: Agent[] };
  usage: { usage: Usage[] };
  /** Something worth a notice (NOTIFY.md), to every synced connection. */
  alert: { alert: Alert };
  alerts: { settings: AlertSettings };
  entry: { threadId: Id; entry: Entry };
  'prompt.suggestion': { threadId: Id; entryId: Id; text: string };
  'entry.text': { threadId: Id; entryId: Id; append: string };
  step: { threadId: Id; entryId: Id; step: Step };
  'step.output': { threadId: Id; entryId: Id; stepId: Id; lines: string[] };
  plan: { threadId: Id; entryId: Id; plan: PlanRow[]; planAt?: number };
  pending: { threadId: Id; pending: Pending };
  'pending.gone': { threadId: Id; id: Id; outcome: PendingOutcome };
  queue: { threadId: Id; queue: QueuedMessage[] };
  review: { threadId: Id };
  /** To local connections that have called sync, whenever anything in it changes. */
  remote: { remote: RemoteState };
  // round 2 (PROTOCOL-2.md)
  /** Its entries changed as a whole (a fork landed, a restore): open it again. */
  'entries.reset': { threadId: Id };
  prompts: { prompts: SavedPrompt[] };
  commands: { threadId: Id; commands: SlashCommand[] };
  git: { projectId: Id; git: GitState };
  settings: { settings: Settings };
  /** MEMORY.md: what changed in a project's memory, never the whole of it. */
  memory: MemoryChange;
  // a terminal in a thread (PROTOCOL-2.md): terminal and terminal.gone to a connection with the thread open,
  // terminal.output only to one attached to the terminal
  terminal: { terminal: Terminal };
  'terminal.gone': { threadId: Id; id: Id };
  'terminal.output': { threadId: Id; terminalId: Id; data: string; offset: number; reset?: true };
  /** PUSH.md: to local connections that have called sync, when the devices that get pushes or the problem change. */
  push: { push: PushState };
  /** LIVE.md (round 23): a computer's live threads, whole, to her own devices. */
  live: { live: LiveSet };
  /** ACCOUNT.md: the account's state, whenever it changes. */
  account: { account: AccountState };
  // the Preview pane (PREVIEW.md): only to the connection that opened the socket
  'preview.ws.message': { socketId: Id; text?: string; data?: string };
  'preview.ws.closed': { socketId: Id; code?: number; reason?: string };
  'preview.changed': { threadId: Id };
  // Lumen's tools (TOOLS.md): to her own devices only
  'preview.ask': { threadId: Id; askId: Id; what: 'console' | 'screenshot' | 'look' };
  mcp: { servers: McpServer[]; icons?: McpServerIcons[]; states?: McpServerState[] };
  // Cloud (CLOUD.md): to members' connections only
  cloud: { cloud: CloudState };
  // Lumi and bots (BOTS.md), to every synced connection
  bot: { bot: Bot };
  'bot.gone': { id: Id };
  bots: { bots: BotsState };
  'bot.activity': { activity: BotActivity };
  // the set (SET.md): to members' connections that have synced
  set: { set: SetState };
  /** UPDATES.md: this computer's update state, to every synced connection. */
  update: { update: UpdateState };
  // schedules (SCHEDULES.md)
  schedule: { schedule: Schedule };
  'schedule.gone': { id: Id };
  'schedules.paused': { paused: boolean };
  // CHANNELS.md
  channels: { channels: BotChannels };
  hook: { hook: Hook };
  'hook.gone': { id: Id };
  // AGENTSETUP.md
  'agent.job': { job: AgentJob };
  /** PROTOCOL-2.md "Spend and budgets": a reply was counted or a budget set; a device showing a figure asks again. */
  spend: SpendEvent;
  // GITHUB.md: the sign-in's state changed
  github: GithubEvent;
  // HEALTH.md: Repair by itself did something.
  'health.did': { entries: DidEntry[] };
  // PROJECTS.md
  'project.job': { job: ProjectJob };
  // side chats and second opinions (PROTOCOL-2.md): to connections with the thread they are beside open
  side: { threadId: Id; side: ThreadShell };
  'side.gone': { threadId: Id; id: Id };
  // IMPORT.md: an import's progress and its end
  import: { job: ImportJob };
}
export type EventName = keyof Events;
export type EventFrame = { [E in EventName]: { event: E; seq: number; data: Events[E] } }[EventName];

/** List events go to every synced connection; thread events only to a connection with the thread open. */
export const THREAD_EVENTS: ReadonlySet<EventName> = new Set([
  'entry',
  'entry.text',
  'prompt.suggestion',
  'step',
  'step.output',
  'plan',
  'pending',
  'pending.gone',
  'queue',
  'review',
  'entries.reset',
  'commands',
  'terminal.gone',
  'terminal.output',
  'side',
  'side.gone',
]);

// ---------- frames ----------

export interface RequestFrame<M extends Method = Method> {
  id: number;
  method: M;
  params: Params<M>;
}
export type ErrorCode = 'bad-request' | 'unauthorized' | 'not-found' | 'conflict' | 'unavailable' | 'internal';
export interface ErrorBody {
  code: ErrorCode;
  message: string;
}
export type ReplyFrame = { id: number; ok: unknown } | { id: number; err: ErrorBody };

export class EngineError extends Error {
  constructor(
    readonly code: ErrorCode,
    message: string,
  ) {
    super(message);
    this.name = 'EngineError';
  }
}

/** The contents of engine.json in the data folder. */
export interface EngineFile {
  port: number;
  token: string;
  pid: number;
  version: string;
  protocol: number;
}

// ---------- notifications (NOTIFY.md) ----------

export type AlertKind = 'request' | 'question' | 'failure' | 'review';

/** Something worth a notice, as facts. The shell shows it; the UI words nothing of it. */
export interface Alert {
  id: Id;
  threadId: Id;
  /** BOTS.md adds finished and limit, only from a bot that watches; TOOLS.md adds note, an agent's `notify_user`. */
  kind: AlertKind | 'finished' | 'limit' | 'note';
  at: Time;
  title: string;
  agentId: string;
  projectId?: Id;
  pendingId?: Id;
  tool?: RequestTool;
  command?: string;
  cwd?: string;
  path?: string;
  url?: string;
  detail?: string;
  exitCode?: number;
  files?: number;
  /** BOTS.md: the bot that tells of it, its name, and a limit's percent used. */
  botId?: Id;
  botName?: string;
  pct?: number;
  /** request: the add-on that asks (ADDONS.md §1.4), by its name. */
  addon?: string;
}

/** The person's choices about notices, kept by the engine for every device. */
export interface AlertSettings {
  phoneIdleMinutes?: number;
  alwaysPhone?: boolean;
  desktopActive?: boolean;
  phoneMuted?: string[];
  kinds: Record<AlertKind, boolean>;
  /** Do not disturb: minutes after midnight on the engine's computer; from later than to crosses midnight. */
  quiet?: { from: number; to: number };
  paused: boolean;
}

export interface AlertsSetParams {
  phoneIdleMinutes?: number;
  alwaysPhone?: boolean;
  kinds?: Partial<Record<AlertKind, boolean>>;
  /** null takes the quiet hours away. */
  quiet?: { from: number; to: number } | null;
  paused?: boolean;
}

// ---------- a terminal in a thread (PROTOCOL-2.md) ----------

/** The person's own shell, run by the engine in a thread's folder. No agent ever reaches one. */
export interface Terminal {
  id: Id;
  threadId: Id;
  /** The shell's program name: "zsh", "bash", "pwsh", "cmd". */
  shell: string;
  cwd: string;
  cols: number;
  rows: number;
  startedAt: Time;
  /** The shell has ended; code absent when a signal or terminal.close ended it. */
  exit?: { at: Time; code?: number };
  /** PROJECTS.md: the project's script it runs, by name; absent for her shell. */
  script?: string;
}

// ---------- a project's memory (MEMORY.md) ----------

export interface MemoryNote {
  id: Id;
  /** 1 to 2,000 characters; may hold line breaks. */
  text: string;
  on: boolean;
  by: 'person' | 'agent';
  agentId?: string;
  threadId?: Id;
  at: Time;
  changedAt?: Time;
}
export interface ProjectMemory {
  projectId: Id;
  on: boolean;
  notes: MemoryNote[];
  /** What a session that starts now is given. */
  given: { notes: number; bytes: number; left: number };
  /** AGENTS.md, CLAUDE.md, GEMINI.md: those the folder has. */
  files: string[];
  origin?: string;
}
export interface MemoryChange {
  projectId: Id;
  on: boolean;
  given: ProjectMemory['given'];
  /** Notes after the change. */
  count: number;
  /** New (at the end) or changed (replace it by id). */
  note?: MemoryNote;
  /** Deleted. */
  gone?: Id;
  /** Every note's id in the new order. */
  order?: Id[];
}
export interface MemoryOffer {
  id: Id;
  text: string;
  state: 'offered' | 'saved' | 'dismissed';
  noteId?: Id;
}

// ---------- push (PUSH.md) ----------

export type PushService = 'fcm' | 'apns';
export type PushProblem = 'no-relay' | 'relay-has-no-push' | 'unreachable' | 'limited' | 'refused';
/** A device's own standing. */
export interface PushMine {
  registered: boolean;
  /** The computer has a relay set; pushes need one. */
  relay: boolean;
  problem?: PushProblem;
}
export interface PushDevice {
  deviceId: Id;
  service: PushService;
  since: Time;
  lastAt?: Time;
}
export interface PushState {
  relay: boolean;
  devices: PushDevice[];
  problem?: PushProblem;
  problemAt?: Time;
}
/** What a sealed push says once the device opens it (the shell's, never the page's; here for the fixtures). */
export type PushMessage =
  | { t: 'alert'; alert: Alert; agent: string; machine: string; machineId: Id; sent: Time }
  | { t: 'gone'; alertId: Id; threadId: Id; machineId: Id; sent: Time }
  | { t: 'live'; live: LiveSet; sent: Time };

/** LIVE.md (round 23): one thread on a phone's live card, and one computer's set of them. */
export type LiveState = 'working' | 'asks' | 'done';
export interface LiveStep {
  kind: StepKind;
  what?: string;
}
export interface LiveThread {
  threadId: Id;
  title: string;
  agentId: string;
  agent: string;
  projectId?: Id;
  project?: string;
  color?: string;
  iconV?: string;
  state: LiveState;
  startedAt: Time;
  step?: LiveStep;
  planDone?: number;
  planOf?: number;
  tool?: RequestTool;
  pendingId?: Id;
  endedAt?: Time;
  files?: number;
}
export interface LiveSet {
  machineId: Id;
  machine: string;
  at: Time;
  threads: LiveThread[];
}

// ---------- the account (ACCOUNT.md) ----------

export type AccountProblem = 'unreachable' | 'not-a-service' | 'refused' | 'too-many' | 'ended' | 'denied' | 'expired' | 'full' | 'provider';
/** A computer as found through the account. A locked one is not of this computer's set: nothing else is readable. */
export interface FoundComputer {
  entryId: string;
  at: Time;
  locked: boolean;
  name?: string;
  os?: string;
  relay?: { address: string; hostId: string };
  self: boolean;
  joined: boolean;
}
/** A request for a code, from a device signed in to the account. */
export interface AccountAsk {
  id: string;
  kind: 'computer' | 'phone';
  code: string;
  at: Time;
  expiresAt: Time;
}
export interface AccountState {
  service?: string;
  signedIn?: { login: string; provider: string; since: Time; business?: boolean; founder?: boolean };
  signingIn?: { userCode: string; verifyAt: string; expiresAt: Time };
  listed: boolean;
  computers: FoundComputer[];
  asks: AccountAsk[];
  asking?: { entryId: string; code: string; expiresAt: Time };
  problem?: AccountProblem;
  /** JOIN.md: requests from new phones her devices may approve, and the one under way here. */
  joins?: AccountJoin[];
  /** r12-settings: `service` is the one this build comes with (a problem with it is the service's, not an address she
   *  gave). Left out otherwise and by an engine before it. */
  builtIn?: boolean;
}
/** JOIN.md: where a request to join stands as this computer sees it. */
export type AccountJoinState = 'asks' | 'elsewhere' | 'waiting' | 'typing' | 'signing' | 'confirm' | 'ended';
export interface AccountJoin {
  id: string;
  at: Time;
  expiresAt: Time;
  state: AccountJoinState;
  /** typing onwards: what the phone says it is called and is (a claim; the digits are the check). */
  name?: string;
  os?: DeviceOs;
  /** confirm: the four digits to type on the new phone. */
  confirm?: string;
  /** signing: the statement this phone's shell signs with its own key. */
  sign?: Statement;
  why?: 'digits' | 'expired' | 'refused' | 'ended' | 'mismatch';
}

// ---------- the Preview pane (PREVIEW.md) ----------

/** A thread's preview: the address its pane shows, and the addresses its agent's runs printed (newest first). */
export interface ThreadPreview {
  /** As the judge writes it: "http://localhost:5173/". Absent when there is none yet or the person cleared it. */
  url?: string;
  by: 'agent' | 'person';
  at: Time;
  noticed?: string[];
}
/** The judge's verdict now. reason says why, in words, for down and refused. */
export interface PreviewCheck {
  state: 'none' | 'ok' | 'down' | 'refused';
  url?: string;
  reason?: string;
}

// ---------- Lumi and bots (BOTS.md) ----------

export interface BotFace {
  blot?: string;
  /** '#rrggbb' */
  color: string;
  /** One or two letters. */
  initials: string;
  /** A picture the person picked: an attachment's id. */
  picture?: Id;
}
export interface BotCaps {
  hour: number;
  day: number;
}
export type WatchScope = 'none' | 'all' | 'projects' | 'threads';
export interface BotWatch {
  scope: WatchScope;
  projectIds?: Id[];
  threadIds?: Id[];
  needs: boolean;
  fails: boolean;
  finishes: boolean;
  /** Says so when an agent's window reaches this percent used (1 to 100). */
  limitPct?: number;
}
export interface Bot {
  id: Id;
  name: string;
  face: BotFace;
  agentId: string;
  model?: string;
  effort?: string;
  brief: string;
  access: Access;
  caps: BotCaps;
  on: boolean;
  watch: BotWatch;
  /** Its conversation now: a thread never in the lists. */
  threadId: Id;
  /** Earlier conversations, newest first. */
  earlier?: Id[];
  lumi?: boolean;
  createdAt: Time;
  order: number;
  run: RunState;
  runsHour: number;
  runsDay: number;
  pendingId?: Id;
  unread?: boolean;
  /** Round 9: the last thing said in its conversation now. */
  last?: BotLast;
  /** Round 9: how it answers; absent: the defaults (BOT_TALK). */
  talk?: BotTalk;
  /** Round 9: a job asks the person for a secret now. */
  secret?: BotSecretAsk;
  /** Round 9: lines and answers that came while nobody had its conversation open. */
  unreadCount?: number;
  /** Round 9: its job has shown no progress since then. */
  stuckSince?: Time;
}
export interface BotLast {
  text: string;
  at: Time;
  by: 'you' | 'bot' | 'line';
}
export interface BotTalk {
  quick: boolean;
  pickModel: boolean;
  sayWorking: boolean;
  /** Minutes, 1 to 60. */
  stuckAfter: number;
  /** TOOLS.md (BOTS-64): "Let it use Lumen" is off. */
  lumenOff?: boolean;
  /** r22-reach: "Let <name> reach your other computers"; absent: read only. */
  reachOthers?: BotReach;
}
export const BOT_TALK: BotTalk = { quick: false, pickModel: false, sayWorking: true, stuckAfter: 5 };
export interface BotSecretAsk {
  id: Id;
  name: string;
  purpose: string;
}
export interface BotSource {
  url: string;
  title: string;
}
export interface BotSearchHit {
  botId: Id;
  threadId?: Id;
  entryId?: Id;
  /** A memory file, its path inside the memory folder. */
  file?: string;
  at: Time;
  snippet: string;
}
export interface BotsState {
  bots: Bot[];
  paused: boolean;
}
export type BotPut = Partial<Pick<Bot, 'name' | 'face' | 'agentId' | 'model' | 'effort' | 'brief' | 'access' | 'caps' | 'on' | 'watch' | 'order' | 'talk'>> & { id?: Id };
export type BotRefusal = 'off' | 'paused' | 'hour' | 'day' | 'busy' | 'agent';
export interface BotSendReply {
  started: boolean;
  refused?: BotRefusal;
}
export type BotJobKind = 'chat' | 'mention' | 'asked' | 'channel' | 'hook' | 'schedule';
export type ToolOutcome = 'ok' | 'refused' | 'failed';
export type ToolRefusal = 'level' | 'above' | 'not-asked' | 'onward' | 'asks-used' | 'calls-used' | 'busy' | 'off' | 'cap' | 'not-found' | 'bad' | 'not-started' | 'denied' | 'unreachable' | 'never';
export interface BotActivity {
  id: Id;
  botId: Id;
  at: Time;
  tool: string;
  outcome: ToolOutcome;
  refused?: ToolRefusal;
  jobThreadId: Id;
  jobEntryId?: Id;
  kind: BotJobKind;
  threadId?: Id;
  args?: string;
  /** r13-bots: what the row is; absent is a call. A row that is not a call fills the fields above too. */
  what?: BotActivityWhat;
  /** r13-bots: the job a call was made in, and a job's own row. */
  jobId?: Id;
  /** r13-bots, told: the line it wrote; saw: the change it kept to itself. */
  note?: BotNote;
  /** r13-bots, job: what began it, how long it took, its agent, what it said it cost, its calls, stopped. */
  said?: string;
  ms?: number;
  agentId?: string;
  usd?: number;
  tokens?: number;
  calls?: number;
  stopped?: boolean;
  /** r13-bots, set: what the person changed. */
  set?: BotSetChange;
}
export type BotActivityWhat = 'call' | 'told' | 'job' | 'saw' | 'set';
export type BotSetField = 'on' | 'agent' | 'model' | 'access' | 'watch' | 'caps';
export interface BotSetChange {
  field: BotSetField;
  from: string;
  to: string;
}
export type BotNoteKind = 'answer' | 'needs' | 'failed' | 'finished' | 'limit' | 'asked' | 'parts' | 'working' | 'stuck' | 'stopped' | 'secret' | 'channel' | 'call';
export interface BotNote {
  botId: Id;
  kind: BotNoteKind;
  threadId?: Id;
  title?: string;
  text?: string;
  agentId?: string;
  fromBot?: Id;
  window?: UsageWindowName;
  pct?: number;
  /** Round 9, parts: the threads an answer spoke of, its sources, the pictures it sent back, the answer it is under. */
  threads?: Id[];
  sources?: BotSource[];
  pictures?: Attachment[];
  entryId?: Id;
  /** stuck, stopped: minutes without progress. */
  minutes?: number;
  /** Round 9, lane voice, call: when the call began and how long it lasted; what was said is the entries between. */
  since?: Time;
  seconds?: number;
}

// ---------- the set of her devices and computers (SET.md) ----------

export type MemberKind = 'device' | 'computer';
/** How this computer reaches another of the set now. */
export type LinkHow = 'this' | 'direct' | 'relay' | 'connecting' | 'unreachable';
export interface Reach {
  addresses: string[];
  relay?: { address: string; hostId: string };
  /** Its remote listener's certificate fingerprint (REMOTE.md's f=). */
  fingerprint?: string;
  at: Time;
}
export interface SetMember {
  id: Id;
  kind: MemberKind;
  name: string;
  os?: DeviceOs;
  addedAt: Time;
  addedBy: Id;
  /** A computer: its machine id (a thread's machineId). */
  machine?: Id;
  /** A device: connected to this computer now. A computer: this one, or linked now. */
  online: boolean;
  link?: LinkHow;
  /** unreachable: since when, and why in words. */
  since?: Time;
  why?: string;
  lastSeenAt?: Time;
  reach?: Reach;
  self?: true;
  /** CRYPTO.md "Links": while linked (a computer) or connected here (a device), whether it is post-quantum. */
  pq?: boolean;
  pqSeen?: boolean;
  pqRefusedAt?: Time;
  /** r24-tailscale: a computer linked now that this one dialled: the route it came up on. */
  route?: RouteInUse;
  /** r24-tailscale: a computer: its routes in the order they are tried (the relay after them). */
  routes?: PeerRoute[];
  /** r24-tailscale: how its routes are tried, when she chose. */
  routeOrder?: RouteOrder;
}
export interface JoinAsk {
  id: Id;
  kind: MemberKind;
  name: string;
  os?: DeviceOs;
  words: string;
  at: Time;
}
export interface SetState {
  setId: string;
  /** The computer that answers. */
  me: Id;
  members: SetMember[];
  /** This computer's guests only. */
  guests: Device[];
  asks?: JoinAsk[];
  /** The code shown now is a guest's. */
  guestCode?: true;
  guestThreadId?: Id;
  /** This computer joining another's set: how it goes. */
  joining?: { state: 'trying' | 'joined' | 'failed'; message?: string; at: Time };
}
/** A member as a signed statement carries it (SET.md). */
export interface StatementMember {
  id: Id;
  kind: MemberKind;
  name: string;
  os?: DeviceOs;
  key?: string;
  tokenHash?: string;
  machine?: Id;
  /** R20-PQ-IDS: only in a `pqkey` statement. */
  pq?: string;
}
/** R20-PQ-IDS: a member's `pqkey` statement, as `set.pqkey` carries it (its member has no name). */
export interface PqKeyStatement {
  v: number;
  set: string;
  kind: 'pqkey';
  member: Omit<StatementMember, 'name'> & { name?: string };
  by: Id;
  at: Time;
  keep?: string[];
  sig?: string;
  pqsig?: string;
}
/** One signed change to the set's list (SET.md). The app shows one only to have its shell sign it (JOIN.md). */
export interface Statement {
  v: number;
  set: string;
  kind: 'add' | 'remove' | 'name' | 'key';
  member: StatementMember;
  by: Id;
  at: Time;
  keep?: string[];
  sig?: string;
  /** R20-PQ-IDS: the signer's ML-DSA-65 signature beside `sig`. */
  pqsig?: string;
}
/** JOIN.md (CONNECT-29, -62): one line of the set's history; a removal with which computers have it. */
export interface HistoryWho {
  id: Id;
  name: string;
  kind: MemberKind;
}
export interface HistoryEntry {
  id: string;
  at: Time;
  kind: 'add' | 'remove' | 'name' | 'key';
  member: HistoryWho;
  by: HistoryWho;
  heard?: { yes: Id[]; notYet: Id[] };
}
export interface SetHistoryReply {
  entries: HistoryEntry[];
}
export interface SetFolders {
  path: string;
  parent?: string;
  folders: { name: string; path: string; git?: true }[];
  more?: true;
}

// ---------- updates (UPDATES.md) ----------

/** Who installs an update on the computer: the app, which carries the engine, or a lone engine itself. */
export type UpdateCarrier = 'app' | 'engine';
export type UpdatePhase = 'idle' | 'checking' | 'downloading' | 'ready' | 'installing' | 'failed';
export interface UpdateOffer {
  version: string;
  build: number;
  notes: string;
  /** From a staged release (a share of computers, or this one because "Get updates first" is on). */
  staged?: boolean;
  size: number;
}
export type UpdateChannel = 'stable' | 'beta';
export interface UpdateState {
  channel?: UpdateChannel;
  /** False: this build has no key or address ("Updates are not set up in this build"). */
  setUp: boolean;
  carrier: UpdateCarrier;
  version: string;
  build: number;
  auto: boolean;
  first: boolean;
  phase: UpdatePhase;
  offer?: UpdateOffer;
  /** A newer build is staged to this share of computers, and this one is not among them yet. */
  stagedShare?: number;
  checkedAt?: number;
  error?: string;
  changed?: { fromBuild: number; version: string; build: number; notes: string };
  wentBack?: { from: number; to: number; at: number };
  /** R22: another computer asked this computer's app to install and restart once its turns end; when. */
  restartAsked?: number;
  /** Build 16: how much of the app's download has come, while it downloads. */
  progress?: { done: number; total?: number };
}
export interface UpdateDownload {
  version: string;
  build: number;
  notes: string;
  url: string;
  sha256: string;
  size: number;
  signature: string;
  format: string;
}

// ---------- schedules (SCHEDULES.md) ----------

export type ScheduleWhen =
  | { kind: 'once'; at: Time }
  | { kind: 'daily'; time: string; days?: number[] }
  | { kind: 'hours'; every: number; from: Time }
  | { kind: 'cron'; line: string }
  // CHANNELS.md: started by its webhook; by its webhook when CI failed
  | { kind: 'hook' }
  | { kind: 'ci' };
export type ScheduleRunState = 'working' | 'done' | 'failed' | 'stopped' | 'skipped' | 'missed';
export type ScheduleRunWhy = 'overlap' | 'dayCap' | 'cantStart' | 'restarted' | 'now';
export interface ScheduleRun {
  id: Id;
  scheduleId: Id;
  dueAt: Time;
  at: Time;
  state: ScheduleRunState;
  why?: ScheduleRunWhy;
  threadId?: Id;
  detail?: string;
  count?: number;
  endedAt?: Time;
}
export interface Schedule {
  id: Id;
  name: string;
  projectId?: Id;
  agentId: string;
  model?: string;
  effort?: string;
  access: Access;
  worktree: boolean;
  text: string;
  when: ScheduleWhen;
  thread: 'new' | 'keep';
  keptThreadId?: Id;
  overlap: 'skip' | 'queue';
  catchUp: number;
  dayMost: number;
  on: boolean;
  offWhy?: 'person' | 'failures' | 'done';
  by: 'person' | 'bot' | 'agent';
  createdAt: Time;
  updatedAt: Time;
  nextAt?: Time;
  waiting?: boolean;
  failures: number;
  last?: ScheduleRun;
  look?: 'failed' | 'paused' | 'missed';
  /** CHANNELS.md: each run is this bot's job; who made it when not she; the webhook that starts it. */
  botId?: Id;
  byId?: Id;
  byName?: string;
  hookId?: Id;
}
export interface ScheduleParams {
  name: string;
  projectId?: Id;
  agentId: string;
  model?: string;
  effort?: string;
  access: Access;
  worktree?: boolean;
  text: string;
  when: ScheduleWhen;
  thread?: 'new' | 'keep';
  overlap?: 'skip' | 'queue';
  catchUp?: number;
  dayMost?: number;
  on?: boolean;
  by?: 'person';
  /** CHANNELS.md: each run a job of this bot (its agent is the bot's). */
  botId?: Id;
}
/** projectId "" is no project; model and effort "" the agent's own. */
export type ScheduleUpdateParams = { id: Id; seen?: boolean } & Partial<Omit<ScheduleParams, 'by'>>;

export * from './types-channels';
export type * from './types-spend-outside';

// ---------- installing, updating and signing in agents (AGENTSETUP.md) ----------

export type AgentJobKind = 'install' | 'update' | 'signIn';
export type AgentJobState = 'working' | 'done' | 'failed' | 'stopped';
export type AgentJobStepState = 'waiting' | 'working' | 'done' | 'failed' | 'skipped';
export interface AgentJobStep {
  id: string;
  title: string;
  /** The command as the person would type it. */
  command?: string;
  state: AgentJobStepState;
  /** What it printed, the last 200 lines; a sign-in's typed text is never in it. */
  output?: string[];
  exitCode?: number;
}
export interface AgentJob {
  id: Id;
  agentId: string;
  kind: AgentJobKind;
  state: AgentJobState;
  startedAt: Time;
  endedAt?: Time;
  steps: AgentJobStep[];
  way?: string;
  /** signIn: the address to open. */
  link?: string;
  /** signIn: the code to type there. */
  code?: string;
  /** signIn: it waits for something typed back: its own words asking. */
  asks?: string;
  words?: string;
  before?: string;
  after?: string;
  /** What a failed install could not take out again. */
  left?: string[];
  /** R22: the computer of the set it runs on, when not the engine this app talks to (set by that engine). */
  machineId?: Id;
}
export interface AgentWay {
  id: string;
  label: string;
  detail?: string;
  commands: string[];
}
export interface AgentPlan {
  agentId: string;
  machine: string;
  install?: AgentWay;
  installNote?: string;
  update?: AgentWay;
  signIn?: AgentWay[];
  signInNote?: string;
  site: string;
  foundAt?: string;
  chosen?: string;
  /** r16-devin: every way it can be installed here, `install` first (Devin's own installer, then Homebrew on a Mac). */
  installWays?: AgentWay[];
  /** r16-devin: while it is not found, the program names Lumen looked for and the folders it looked in. */
  lookedFor?: string[];
  lookedIn?: string[];
}

// ---------- Lumen's tools and her own MCP servers (TOOLS.md) ----------

/** An environment value (a program) or a header (an address). A secret's value is never sent back: `set` says one is kept. */
export interface McpValue {
  key: string;
  value?: string;
  secret?: boolean;
  set?: boolean;
}
/** Round 16 (TOOLS.md, "Which server a step used"): a server's or tool's own picture, checked by the engine, as a
 *  `data:` URI; `dark` only where the server gave one of its own for a dark look. */
export interface McpIcon {
  light?: string;
  dark?: string;
}
export interface McpToolIcon {
  tool: string;
  icon: McpIcon;
}
export interface McpServerIcons {
  server: string;
  icon?: McpIcon;
  tools?: McpToolIcon[];
}

/** Round 23 settings (polish 17, feature `mcp-state`): one of her servers as the engine found it when it last asked it
 *  `initialize` and `tools/list` (never a tool called). */
export interface McpServerState {
  server: Id;
  started: boolean;
  tools?: number;
  why?: 'sign-in' | 'no-start' | 'timeout' | 'no-answer';
  /** The engine's own short words ("it answered 401"); never a secret. */
  detail?: string;
  at: Time;
}

export interface InstalledSkill { id: Id; name: string; description: string; source: string; path: string }
export interface McpCandidate { source: string; server: McpServerPut; omitted: boolean }
export interface McpDiscovery { skills: InstalledSkill[]; candidates: McpCandidate[]; body?: string }
export interface McpAppCard { id: Id; entryId: Id; server: string; tool: string }
export interface McpAppsReply { cards: McpAppCard[]; html?: string; input?: string; result?: string }
export interface McpServer {
  gateway?: boolean;
  exceptions?: Id[];
  id: Id;
  /** A short word: how agents name its tools. */
  name: string;
  on: boolean;
  /** Empty or absent: every project. */
  projects?: Id[];
  transport: 'stdio' | 'http';
  command?: string;
  args?: string[];
  url?: string;
  env?: McpValue[];
  headers?: McpValue[];
  createdAt: Time;
}
export interface McpServerPut {
  gateway?: boolean;
  id?: Id;
  name: string;
  on?: boolean;
  projects?: Id[];
  transport: 'stdio' | 'http';
  command?: string;
  args?: string[];
  url?: string;
  env?: McpValue[];
  headers?: McpValue[];
}
export interface PreviewAnswer {
  askId: Id;
  url?: string;
  title?: string;
  console?: string[];
  png?: string;
  cannot?: string;
}

// ---------- spend and budgets (PROTOCOL-2.md, round 9 lane spend; feature `spend`) ----------

/** What a set of replies used. `usd` counts only replies whose agent said what they cost (`priced` of them). */
export interface SpendSum {
  usd: number;
  replies: number;
  priced: number;
  input: number;
  output: number;
  cacheRead: number;
  cacheWrite: number;
}
/** A breakdown's row: a project (its id; "" for threads with no project), an agent, a model ("" none named), a thread. */
export interface SpendRow extends SpendSum {
  key: string;
}
/** One day of the month on the computer's calendar: its local midnight. */
export interface SpendDay extends SpendSum {
  day: Time;
}
export type BudgetLevel = 'ok' | 'warn' | 'over';
/** A monthly budget for all agents (no projectId) or one project's, and this month's spend on what it covers. */
/** r11-more: what a budget counts; absent on the wire, dollars. */
export type BudgetUnit = 'usd' | 'tokens';
export interface Budget {
  projectId?: Id;
  usd: number;
  spent: number;
  level: BudgetLevel;
  /** Absent: dollars. `tokens`: `tokens` is its limit and `spentTokens` what is used of it (`usd` is then 0). */
  unit?: BudgetUnit;
  tokens?: number;
  spentTokens?: number;
}
/** The month at this month's rate so far: a forecast, never a figure spent. */
export interface SpendForecast {
  usd: number;
  perDay: number;
}
/** `spend.get`: this month on the engine's computer's calendar. */
export interface SpendReport {
  start: Time;
  end: Time;
  now: Time;
  month: SpendSum;
  today: SpendSum;
  days: SpendDay[];
  projects: SpendRow[];
  agents: SpendRow[];
  models: SpendRow[];
  threads: SpendRow[];
  forecast?: SpendForecast;
  budgets: Budget[];
  /** r12-settings: the last 24 hours, 30 days and 90 days back from `now`. Left out by an engine before it. */
  recent?: SpendRecent;
  /** r12-settings: the last 30 days by project and by agent, for their graphs. Left out by an engine before it. */
  trend?: SpendTrend;
  /** r13-bots: the last 90 calendar days by agent and each day's replies, for This month's one chart. */
  daily?: SpendDaily;
  /** r24-usage: the last 24 hours by the hour and by agent kind, for Spending's 24 hours. Left out by an engine before it. */
  hourly?: SpendHourly;
  /** r29-spending (Sam's 132): what the agents used outside Lumen, from their own histories. */
  outside?: SpendOutside;
}
/** r24-usage: the last 24 hours from the hour `now - 24 h` falls in (UTC, on the hour), by agent kind (every instance
 *  together), costliest first; `totals` each kind's whole 24 hours in the same order; `replies` each hour's. */
export interface SpendHourly {
  start: Time;
  hours: number;
  agents: SpendSeries[];
  totals: SpendRow[];
  replies: number[];
}
export interface SpendDaily {
  start: Time;
  days: number;
  agents: SpendSeries[];
  replies: number[];
}
/** r12-settings: what was used in the last 24 hours, 30 days and 90 days, counted back from now. */
export interface SpendRecent {
  day: SpendSum;
  days30: SpendSum;
  days90: SpendSum;
}
/** r12-settings: a project's or an agent's dollars and tokens on each day of a trend, oldest first; key `*` is the rest. */
export interface SpendSeries {
  key: string;
  usd: number[];
  tokens: number[];
}
/** r12-settings: the last days on the computer's calendar from `start` (its local midnight), one value a day. */
export interface SpendTrend {
  start: Time;
  days: number;
  projects: SpendSeries[];
  agents: SpendSeries[];
}
export interface SpendEstimate {
  usd: number;
  samples: number;
  from: 'thread' | 'project';
}
/** `spend.thread`: one thread's spend. */
export interface ThreadSpend {
  threadId: Id;
  all: SpendSum;
  today: SpendSum;
  month: SpendSum;
  models: SpendRow[];
  first?: Time;
  estimate?: SpendEstimate;
  session?: string;
  /** Why a new turn here would not start now (a spent budget), in the words a send is refused with. */
  stop?: string;
}
export interface SpendCrossed {
  projectId?: Id;
  level: BudgetLevel;
  spent: number;
  usd: number;
  unit?: BudgetUnit;
  tokens?: number;
  spentTokens?: number;
}
export interface SpendEvent {
  threadId?: Id;
  crossed?: SpendCrossed;
}

/** PROTOCOL-2.md, "Undo This Turn": what `thread.undoTurn` did. */
export interface UndoTurnReply {
  /** The branch that keeps every message. */
  branchId: Id;
  /** The person's messages that left the thread. */
  turns: number;
  /** The files: put back, none to put back, or left as they are (its checkpoint was taken in another checkout). */
  files: 'restored' | 'none' | 'elsewhere';
  restore?: Restore;
  /** The message's words, when they went back into the message box. */
  draft?: string;
}

// ---------- Health (HEALTH.md, round 9 lane repair) ----------
export type HealthLevel = 'ok' | 'warn' | 'fail' | 'fixed' | 'couldnt';
export interface HealthCheck {
  id: string;
  title: string;
  level: HealthLevel;
  words: string;
  /** What Repair would do about it. */
  fix?: string;
  /** A part of Settings where she can see to it herself. */
  go?: string;
}
export interface HealthRun {
  kind: 'look' | 'repair' | 'byItself';
  at: Time;
  checks: HealthCheck[];
}
export interface DidEntry {
  id: Id;
  at: Time;
  check: string;
  outcome: 'done' | 'couldnt';
  words: string;
}
export interface CrashRecord {
  id: Id;
  at: Time;
  words: string;
  place?: string;
  version: string;
}
export interface BackupCounts {
  projects: number;
  threads: number;
  messages: number;
}
export interface BackupInfo {
  id: string;
  at: Time;
  bytes: number;
  why: 'auto' | 'hand' | 'beforeRestore' | 'beforeReset' | 'kept';
  counts: BackupCounts;
  version: string;
}
export interface BackupLook {
  backup: BackupInfo;
  now: BackupCounts;
  keptAs: string;
  working: number;
}
export interface CliState {
  onPath: boolean;
  added: boolean;
  command?: string;
  file?: string;
  lines?: string;
  note?: string;
}
export interface HealthState {
  selfRepair: boolean;
  lastLook?: Time;
  lastRun?: HealthRun;
  did: DidEntry[];
  crashes: CrashRecord[];
  backups: BackupInfo[];
  /** The computer's own app only. */
  cli?: CliState;
  working: number;
}
export interface HealthReport {
  text: string;
  name: string;
}

// ---------- a project's own parts (PROJECTS.md) ----------

/** One of a project's scripts, as she set it: run by her login shell, with her rights. */
export interface ProjectScript {
  name: string;
  command: string;
  /** Runs when a thread of the project gets a worktree, before its agent starts there. One at most. */
  setup?: boolean;
}
/** Where new projects go on a computer: folder absent until chosen at the computer itself. */
export interface ProjectsHome {
  folder?: string;
  suggested: string;
}
/** A clone on a computer, with git's own words. */
export interface ProjectJob {
  id: Id;
  /** Round 26: `move`, a project moved to another computer (`source` its folder here, `path` its folder there). */
  kind: 'clone' | 'move';
  machineId: Id;
  source: string;
  path: string;
  state: 'working' | 'done' | 'failed' | 'stopped';
  startedAt: Time;
  endedAt?: Time;
  output?: string[];
  projectId?: Id;
  words?: string;
}
/** One "always in this project" answer. */
export interface ProjectGrant {
  tool: RequestTool;
  key: string;
}

// ---------- Cloud (CLOUD.md) ----------

export type CloudProvider = 'hetzner' | 'digitalocean' | 'azure';
/** An Azure subscription the sign-in can see; `why` when nothing can be made in it. */
export interface CloudSubscription {
  id: string;
  name: string;
  why?: string;
}
export interface Money {
  amount: number;
  currency: string;
}
export interface CloudSize {
  id: string;
  cpus: number;
  memoryGb: number;
  diskGb: number;
  monthly?: Money;
  /** The places it can be ordered in now, by id. */
  places?: string[];
  suggested?: boolean;
}
export interface CloudPlace {
  id: string;
  name: string;
}
export interface CloudServer {
  id: Id;
  provider: CloudProvider;
  name: string;
  size: CloudSize;
  place: CloudPlace;
  askedAt: Time;
  runningAt?: Time;
  joinedAt?: Time;
  stage: 'asked' | 'making' | 'setting-up' | 'joined' | 'failed' | 'gone';
  /** What the provider last said; absent while it isn't known. */
  power?: 'on' | 'off' | 'starting' | 'stopping';
  member?: Id;
  machineId?: Id;
  problem?: string;
  busy?: 'on' | 'off' | 'delete';
  /** Its setting up, step by step (CLOUD.md, "Seeing it set itself up"); absent for a server made before. */
  setup?: CloudSetup;
  /** Round 22: a machine of hers Lumen didn't make, which Lumen was set up on (never deleted by Lumen). */
  existing?: boolean;
  /** Round 22: how Lumen was set up on it. */
  way?: CloudWay;
}
/** Round 22: how Lumen is set up on a machine she already has. */
export type CloudWay = 'ssh' | 'command' | 'run-command';
/** Round 22: a machine in her account Lumen didn't make and isn't setting up. */
export interface CloudMachine {
  provider: CloudProvider;
  providerId: string;
  name: string;
  place?: string;
  size?: string;
  cpus?: number;
  memoryGb?: number;
  monthly?: Money;
  power?: 'on' | 'off' | 'starting' | 'stopping';
  os?: 'linux' | 'windows' | 'other';
  system?: string;
  address?: string;
  createdAt?: Time;
  /** Lumen is on it: the member of her set it is. */
  member?: Id;
  /** The ways open; empty when none is (`why` says so). */
  ways?: CloudWay[];
  why?: string;
  /** The provider's page for it, where its console is. */
  console?: string;
}
export interface CloudHostKey {
  kind: string;
  fingerprint: string;
  known?: boolean;
  address: string;
  port: number;
}
export interface CloudSetUpParams {
  provider: CloudProvider;
  providerId: string;
  way: CloudWay;
  user?: string;
  address?: string;
  port?: number;
  hostKey?: string;
}
export type CloudStepId = 'downloaded' | 'checked' | 'installed' | 'started' | 'joined' | 'ready';
export interface CloudStep {
  id: CloudStepId;
  state: 'waiting' | 'working' | 'done' | 'failed' | 'late';
  startedAt?: Time;
  endedAt?: Time;
  /** Its time limit from when it began. */
  limitSecs: number;
  why?: string;
}
export interface CloudSetup {
  steps: CloudStep[];
  /** The last lines of its set-up log, with anything like a code, key or token taken out. */
  log?: string[];
  heardAt?: Time;
  script?: number;
  engineBuild?: number;
}
export interface CloudOther {
  provider: CloudProvider;
  providerId: string;
  name: string;
  size?: string;
  place?: string;
  createdAt?: Time;
}
export interface CloudState {
  ready: 'yes' | 'not-built' | 'no-keystore';
  relay: boolean;
  /** `account`, `signingIn` and `subscriptions` are Azure's (r17): who is signed in with Microsoft and in which subscription, a sign-in open in the browser, and the subscriptions to choose from. */
  providers: { provider: CloudProvider; token: boolean; problem?: string; account?: string; signingIn?: boolean; subscriptions?: CloudSubscription[] }[];
  /** Round 22: every other machine in her accounts. */
  machines?: CloudMachine[];
  servers: CloudServer[];
  others?: CloudOther[];
}
export interface CloudOffers {
  provider: CloudProvider;
  sizes: CloudSize[];
  places: CloudPlace[];
}
export interface MachineUpkeep {
  helper: boolean;
  needed: boolean;
  packages?: string[];
  since?: Time;
  running: number;
  restartingAt?: Time;
}
