// A whole engine in memory, speaking the protocol. The app runs on it in a browser and in every test.
// It behaves like lumen-engine: threads with fake agents that stream replies in batches (at most ~30 events a
// second per thread), ask before commands their access level makes them ask for, ask questions, fail with a log,
// leave changes to review, queue messages, and so on. Nothing here touches a network or a disk.
import { MockOnce } from './once';
import { FrameEngine, type EventListener, type StatusListener } from '../engine';
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import { METHODS, check } from '../../protocol/schema';
import { blankShell, uid, type Act, type MockThread, type ReviewFileSpec, type World } from './world';
import { seedFolders } from './folders-demo';

export interface MockOptions {
  /** Nothing runs by itself: agents stay where the data set left them. Answers still take effect. */
  still?: boolean;
  /** Multiplies every delay. 0 runs scripts as fast as the event loop allows (tests). */
  speed?: number;
  /** A delay before each reply, in ms, to look like a real connection. */
  latency?: number;
  now?: () => number;
  /** A phone's connection (REMOTE.md): the local-only methods answer unauthorized. */
  client?: boolean;
  /** A phone whose computer does not answer: the status says unreachable until `reachable` is set and Try again
   *  (reconnect) is pressed. */
  unreachable?: boolean;
  /** Round 2's parts this engine says it has (PROTOCOL-2.md); all of them by default. */
  features?: string[];
  /** ACCOUNT.md: the account as it starts (`?account=out` or `in`); absent, the engine has no account. */
  account?: 'out' | 'in';
  /** r17-terms: a guest's connection (`?guest=1`): it watches and comments; what reaches an agent is refused. */
  guest?: boolean;
}
/** r17-terms: what a guest may not call, as the engine's `set/door.rs` `TO_AGENTS` (with `thread.update` of what runs). */
const TO_AGENTS = new Set(['thread.create', 'thread.send', 'thread.stop', 'thread.retry', 'thread.unqueue', 'pending.answer', 'review.send', 'thread.steer', 'thread.requeue', 'thread.sendNow', 'thread.fork', 'thread.editResend', 'thread.retryWith', 'thread.undoTurn', 'memory.offer', 'side.open', 'side.opinion', 'bot.mention', 'bot.send']);
export const ROUND2 = ['question-files','worktrees', 'git', 'pull-requests', 'checkpoints', 'forks', 'steer', 'attachments', 'send-later', 'queue-order', 'prompts', 'search', 'mentions', 'pin', 'paging', 'export', 'settings', 'terminal', 'memory', 'project-icons', 'push', 'bots', 'bot-asides', 'schedules', 'send-once', 'undo-turn', 'keep-awake', 'kept-runs', 'agent-instances', 'dictionary', 'favourites'];
// PREVIEW.md: the Preview pane, in mock/preview.ts.
ROUND2.push('preview');
// AGENTS-B.md: agents' access notes and a reply's spend.
ROUND2.push('access-notes', 'spent');
// r16-opencode: Stop and send, and what a reply waits on as its agent says.
ROUND2.push('stop-and-send', 'agent-wait');
// r27-steer: Send now takes a queued message with pictures or files into the working reply (mock/work.ts `steer`).
ROUND2.push('steer-files');
// r27-steer (97): every agent steered while it works, as the engine; Send now never stops a reply.
ROUND2.push('steer-all');
// r23-inbox: new threads named after their first reply (settings.nameThreads).
ROUND2.push('thread-names','utility-models');
// UPDATES.md: the computer's updates (mock/updates.ts).
ROUND2.push('updates');
// PROTOCOL-2.md, "A file a reply points to" (round 9): mock/reply.ts.
ROUND2.push('reply-files');
// Round 9: archive, tags and folders (mock/filing.ts).
ROUND2.push('archive', 'tags', 'folders');
// Round 27 (lane lists, Sam's 96): her own order of the Inbox and Threads, kept with the settings (mock/settings.ts).
ROUND2.push('list-order');
// Round 28 (lane folders, Sam's 105): her thread folders, kept with the settings (mock/folders.ts).
ROUND2.push('thread-folders');
// Revert and stage from the review (PROTOCOL.md, round 9), in mock/review-git.ts.
ROUND2.push('review-revert', 'review-stage');
// The Files panel (PROTOCOL-2.md, round 9), in mock/files.ts.
ROUND2.push('files-panel');
// Round 16 (ghlinks): paths a reply names (mock/files.ts).
ROUND2.push('reply-paths');
ROUND2.push('gh-look');
// AGENTSETUP.md: installing, updating and signing in agents, in mock/agentsetup.ts.
ROUND2.push('agent-setup');
// TOOLS.md: Lumen's tools for threads, with their switch, and her own MCP servers (mock/tools.ts).
ROUND2.push('thread-tools', 'mcp-servers');
// Round 23 settings (polish 17): whether each of her servers started (mock/tools.ts).
ROUND2.push('mcp-state', 'mcp-gateway');
// r13-agents: an agent's own environment values and sign-in by API key (mock/agent-env.ts).
ROUND2.push('agent-env');
// PROTOCOL-2.md, "Spend and budgets" (round 9, lane spend): mock/spend.ts.
ROUND2.push('spend');
// GITHUB.md (round 9, lane github): branches, stashes, history, conflicts and GitHub, in mock/github.ts.
ROUND2.push('branches', 'stashes', 'history', 'conflicts', 'github');
// Round 28 (lane review): the Review page's board, in mock/review-board.ts.
ROUND2.push('review-board');
// HEALTH.md: Check Lumen, Repair, backups, the report and the command, in mock/health.ts.
ROUND2.push('health');
// CHANNELS.md: a bot on Telegram, Discord and Slack, webhooks, a bot's schedules and repositories (mock/channels.ts).
ROUND2.push('official-lumi', 'bot-channels', 'hooks', 'bot-repos', 'bot-schedules');
// PROJECTS.md: a clone or a new folder, scripts and the Run key, the Always Allowed list (mock/projects.ts).
ROUND2.push('project-new', 'project-scripts', 'project-grants');
const PROJECTS = new Set(['project.home', 'project.homeSet', 'project.clone', 'project.make', 'project.jobs', 'project.jobStop', 'project.scripts', 'project.suggested', 'project.grants', 'project.grantRemove']);
// Round 26 (PROJECTS.md): a thread made a project, a project moved to another computer (mock/project-move.ts).
ROUND2.push('project-move');
const MOVES = new Set(['project.fromThread', 'project.movePlan', 'project.move', 'project.receive']);
// CLOUD.md: her cloud servers and a machine's restarts (mock/cloud.ts).
ROUND2.push('cloud', 'machine-upkeep');
// PROTOCOL-2.md, round 9: side chats, second opinions and gists (mock/side.ts).
ROUND2.push('side-chats', 'second-opinion', 'gist');
// R29 (137, 138): side chats kept, five a thread, and their agent changed as a thread's (mock/side.ts).
ROUND2.push('side-chats-kept', 'side-access');
// IMPORT.md (r14-import): threads from other apps on this computer (mock/import.ts).
ROUND2.push('import');
// THEMES.md (round 16): themes, their versions and the computer's default (mock/themes.ts).
ROUND2.push('themes');
// R24-PETS.md: her composer pets and Draw me a pet (mock/pets.ts).
ROUND2.push('pets');
// REACH.md (round 22): a thread that reaches her other computers; the shoot puts its requests and cards in.
ROUND2.push('reach-computers');
// R25-WAKE.md: a helper that ends tells its thread's agent by itself (a `helpers-told` notice and a turn of its own).
ROUND2.push('helpers-wake');
// r27-computer (COMPUTER.md): using this computer (mock/computer.ts; scenes by ?computer=).
ROUND2.push('computer-use');
// ADDONS.md (round 19): the add-on methods answered by mock/addons.ts, only with a scene (?addons=demo|manage|phone|worst|none).
if (typeof location !== 'undefined' && new URLSearchParams(location.search).has('addons')) ROUND2.push('addons', 'addon-manage');
/** Settings' methods (SETTINGS.md), in mock/settings.ts. */
const SETTINGS = new Set(['settings.get', 'settings.set', 'acp.put', 'acp.remove', 'engine.cost', 'instance.put', 'instance.remove', 'programs.find', 'agent.env', 'agent.envSet']);
/** What "/" offers in a thread: the agent's own commands and Lumen's. */
const COMMANDS: P.SlashCommand[] = [
  { name: 'compact', description: 'Shorten the conversation the agent keeps', source: 'agent' },
  { name: 'review', description: 'Ask for a review of the changes', source: 'agent' },
  { name: 'init', description: 'Write the agent\'s notes for this project', source: 'agent' },
  { name: 'undo', description: 'Put the files back as they were before the last message', source: 'lumen' },
  { name: 'fork', description: 'Start a new thread from here', source: 'lumen' },
  { name: 'worktree', description: 'Move this thread to a worktree of its own', source: 'lumen' },
];
const WORK = new Set(['thread.steer', 'thread.requeue', 'thread.sendNow', 'thread.fork', 'thread.editResend', 'thread.retryWith', 'thread.export', 'attachment.begin', 'attachment.chunk', 'attachment.end', 'attachment.fromPath', 'attachment.read', 'files.search', 'prompts.list', 'prompts.put', 'prompts.remove', 'search', 'thread.undo', 'thread.undoTurn', 'thread.restore.undo', 'thread.isolate', 'thread.merge', 'thread.discard', 'git.state', 'git.branches', 'git.log', 'git.commit', 'git.message', 'git.push', 'git.pull', 'pr.create', 'pr.refresh']);

interface Run {
  stopped: boolean;
  wake: Set<() => void>;
  /** A side chat's or a second opinion's run plays even while the data set holds still: it is the person's own. */
  free?: boolean;
  answer?: (a: Answer) => void;
}
type Answer = {
  decision?: P.Decision;
  scope?: P.Scope;
  choiceId?: string;
  text?: string;
  // Round 9, lane cards (PROTOCOL.md pending.answer): a Deny's words, a level with an allow, every question's answer,
  // Skip, and a secret's value.
  note?: string;
  access?: P.Access;
  answers?: P.QuestionAnswer[];
  skip?: boolean;
  secret?: string;
};
class Stopped extends Error {}

const clone = <T>(v: T): T => (v === undefined ? v : JSON.parse(JSON.stringify(v)));
const COLORS = ['#2f9e8f', '#d08a2b', '#4f7fd6', '#b0527a', '#6d8f2f', '#8a5fd1'];
const firstSentence = (s: string) => {
  const t = s.replace(/\s+/g, ' ').trim();
  const m = t.match(/^(.+?[.!?])(\s|$)/);
  return (m ? m[1] : t).slice(0, 200);
};

/** r23-inbox: the stand-in namer: what she typed, without "can u" and the like, in sentence case, six words at most. */
export function mockTitle(t: string): string {
  const w = t.trim().split(/\s+/);
  while (w.length > 1 && /^(can|u|you|please|hi|pls)$/i.test(w[0])) w.shift();
  const s = w.slice(0, 6).join(' ').replace(/[?.!]+$/, '');
  return s ? s[0].toUpperCase() + s.slice(1) : t;
}

export class MockEngine extends FrameEngine {
  /** r23-inbox: threads whose title was set by hand, and those already named. */
  private readonly titledByHand = new Set<string>();
  private readonly nameDue = new Set<string>();
  private seq = 0;
  private said = false;
  private synced = false;
  private opened = new Set<string>();
  private listeners = new Set<EventListener>();
  private statuses = new Set<StatusListener>();
  private runs = new Map<string, Run>();
  private threads = new Map<string, MockThread>();
  private preAnswers = new Map<string, Answer>();
  private outbox: P.EventFrame[] = [];
  private busy = 0;
  private flushing = false;
  private timers = new Set<ReturnType<typeof setTimeout>>();
  private closed = false;
  readonly calls: { method: P.Method; params: unknown }[] = [];
  private readonly once = new MockOnce();
  readonly opts: Required<Omit<MockOptions, 'now' | 'account' | 'guest'>> & { now: () => number; account?: MockOptions['account']; guest?: boolean };

  constructor(
    private w: World,
    opts: MockOptions = {},
  ) {
    super();
    this.opts = { still: false, speed: 1, latency: 0, client: false, unreachable: false, features: ROUND2, now: () => Date.now(), ...opts };
    this.reachable = !this.opts.unreachable;
    for (const t of w.threads) this.threads.set(t.shell.id, t);
    seedFolders(w); // Round 28 (lane folders): `?folders=demo`.
    // Threads the data set leaves working carry on by themselves.
    queueMicrotask(() => {
      if (this.opts.still || this.closed) return;
      for (const t of this.threads.values()) if (t.shell.run === 'working' && t.resume) this.start(t, t.resume, false);
    });
  }

  private now() {
    return this.opts.now();
  }

  // ---------- frames ----------
  listen(fn: EventListener) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }
  onStatus(fn: StatusListener) {
    this.statuses.add(fn);
    fn(this.closed ? 'closed' : this.reachable ? 'open' : 'unreachable');
    return () => this.statuses.delete(fn);
  }
  /** The demo a phone's Connect screen offers: no computer behind it. */
  isDemo = false;
  /** The computer this engine runs on, by name. */
  get machineName() {
    return this.w.machines.find((m) => m.self)?.name ?? '';
  }
  /** Whether the computer answers (the checkers set it on a phone's mock). */
  reachable: boolean;
  /** Try again, on a phone: connecting, then open if the computer answers now. */
  reconnect() {
    if (this.closed) return;
    this.statuses.forEach((f) => f('connecting'));
    this.later(() => this.statuses.forEach((f) => f(this.reachable ? 'open' : 'unreachable')), 300 * this.opts.speed);
  }
  /** The computer removes this phone: its next hello is refused (the checkers). */
  removeThisDevice() {
    this.reachable = false;
    this.statuses.forEach((f) => f('removed'));
  }
  /** HEALTH.md, the checkers: Repair by itself did something. */
  async healthDid() {
    (await import('./health')).didNow(this as never);
  }
  /** The computer stops answering (the checkers). */
  drop() {
    this.reachable = false;
    this.statuses.forEach((f) => f('unreachable'));
  }
  close() {
    this.closed = true;
    for (const r of this.runs.values()) this.abort(r);
    for (const t of this.timers) clearTimeout(t);
    this.timers.clear();
    this.statuses.forEach((f) => f('closed'));
  }
  /** Timers the mock holds right now (the idle check reads it). */
  get pendingTimers() {
    return this.timers.size;
  }

  /** @internal mock/side.ts: what a side chat's or a second opinion's agent does with a message. */
  sideActs?: (t: MockThread, text: string) => Act[] | undefined;
  /** @internal mock/bots.ts (BOTS.md): bots' conversations, never in the lists; their shells go out as the bot. */
  botThreads?: Set<string>;
  botShell?: (s: P.ThreadShell) => void;
  botEnded?: (t: MockThread, e: P.AgentEntry | undefined) => void;
  /** @internal mock/spend.ts: a reply that ended is counted; a new turn at a spent budget is refused (in words). */
  spendEnded?: (t: MockThread, e: P.AgentEntry | undefined) => void;
  spendStop?: (method: P.Method, p: Record<string, unknown>) => string | undefined;
  private emit<E extends P.EventName>(event: E, data: P.Events[E]): void {
    if (this.closed || !this.synced) return;
    if (event === 'shell' && this.botThreads?.has((data as P.Events['shell']).thread.id)) return void this.botShell?.((data as P.Events['shell']).thread);
    // A side chat's or second opinion's shell goes out as `side`, to whoever has its thread open (mock/side.ts).
    const side = event === 'shell' ? (data as P.Events['shell']).thread : undefined;
    if (side?.sideOf) return void this.emit('side', { threadId: side.sideOf.threadId, side });
    if (P.THREAD_EVENTS.has(event) && !this.opened.has((data as { threadId: string }).threadId)) return;
    const frame = { event, seq: ++this.seq, data: clone(data) } as P.EventFrame;
    // In seq order always: while frames wait for a reply to go out, later ones wait behind them.
    if (this.busy || this.outbox.length) this.outbox.push(frame);
    else this.deliver([frame]);
  }
  private deliver(frames: P.EventFrame[]) {
    for (const f of frames) for (const l of this.listeners) l(f);
  }
  private later(fn: () => void, ms: number) {
    const h = setTimeout(() => {
      this.timers.delete(h);
      fn();
    }, ms);
    this.timers.add(h);
    return h;
  }

  protected async request<M extends P.Method>(method: M, params: P.Params<M>): Promise<P.Reply<M>> {
    if (this.closed) throw new EngineError('unavailable', 'closed');
    if (!this.reachable) throw new EngineError('internal', 'not connected');
    // The call log keeps an attachment piece's size, not its bytes, so a 20 MB file does not live on in it.
    const pc = params as { data?: string };
    this.calls.push({ method, params: method === 'attachment.chunk' && typeof pc.data === 'string' ? { ...clone(params), data: undefined, dataLength: pc.data.length } : clone(params) });
    const spec = METHODS[method];
    if (!spec) throw new EngineError('bad-request', `no method ${method}`);
    const errs = check(spec.params, params ?? {});
    if (errs.length) throw new EngineError('bad-request', errs.join('; '));
    if (!this.said && method !== 'hello') throw new EngineError('unauthorized', 'hello first');
    if (this.opts.latency) await new Promise((r) => setTimeout(r, this.opts.latency));
    this.busy++;
    try {
      // REMOTE.md (round 9): a sendId done once, an Allow checked against what was shown (mock/once.ts).
      const out = (await this.once.run(method, params, () => [...this.threads.values()].flatMap((t) => t.pending), () => this.handle(method, params as never))) as P.Reply<M>;
      return clone(out ?? ({} as P.Reply<M>));
    } finally {
      this.busy--;
      if (!this.busy && this.outbox.length && !this.flushing) {
        this.flushing = true;
        // After the caller has seen the reply: an answer arrives before the events it caused.
        setTimeout(() => {
          this.flushing = false;
          if (this.busy) return;
          const frames = this.outbox.splice(0);
          this.deliver(frames);
        }, 0);
      }
    }
  }

  private thread(id: string) {
    const t = this.threads.get(id);
    if (!t) throw new EngineError('not-found', `no thread ${id}`);
    return t;
  }
  private agentOf(t: MockThread) {
    return this.w.agents.find((a) => a.id === t.shell.agentId);
  }

  private snapshot(): P.Snapshot {
    return {
      seq: this.seq,
      engine: this.info(),
      machines: this.w.machines,
      agents: this.w.agents,
      projects: this.w.projects,
      threads: [...this.threads.values()].filter((t) => !this.botThreads?.has(t.shell.id) && !t.shell.sideOf).map((t) => t.shell),
      usage: this.w.usage,
      // The settings as kept, or the defaults: the same as mock/settings.ts makes, without loading it.
      ...(this.has('settings') ? { settings: this.w.settings ?? { defaultModels: {}, defaultEfforts: {}, defaultAccess: 'acceptEdits', defaultWorktree: false } } : {}),
      ...(this.opts.guest ? { guest: { owner: `the owner of ${this.w.machines.find((m) => m.self)?.name ?? 'this computer'}` } } : {}),
    };
  }
  /** NOTIFY.md: all on, no quiet hours, not paused. */
  alertSettings: P.AlertSettings = { alwaysPhone: false, phoneIdleMinutes: 2, kinds: { request: true, question: true, failure: true, review: true }, paused: false };
  /** PROTOCOL.md "A held engine": what this stand-in says it holds (the checkers set it). */
  held: P.Held[] = [];
  private info(): P.EngineInfo {
    return { version: '0.1.0-mock', protocol: 1, machineId: this.w.machineId, features: ['mock', 'remote', 'pq', 'alerts', 'inbox-day', 'cost', 'comments', ...this.opts.features, ...(this.opts.account ? ['account'] : [])], ...(this.held.length ? { held: this.held } : {}) };
  }
  private has(f: string) {
    return this.opts.features.includes(f);
  }
  private detail(t: MockThread, limit = 200): P.ThreadDetail {
    // Paging: the newest entries only, and whether older ones exist.
    const n = this.has('paging') ? Math.max(1, limit) : Infinity;
    return {
      shell: t.shell,
      entries: t.entries.length > n ? t.entries.slice(-n) : t.entries,
      pending: t.pending,
      queue: t.queue,
      ...(t.draft ? { draft: t.draft } : {}),
      ...(this.has('paging') ? { more: t.entries.length > n } : {}),
      ...(this.has('checkpoints') ? { restores: (t.restores ?? []).slice(-20) } : {}),
      ...(this.opts.features.length ? { commands: t.commands ?? COMMANDS } : {}),
    };
  }
  /** Round 2's methods, in a module of their own loaded when first used (so the browser's first script stays small). */
  private work?: Promise<typeof import('./work')>;
  /** @internal mock/work.ts sets it: what happens when a run ends. */
  afterRun?: (t: MockThread) => void;

  private r22?: typeof import('./agents-r22');
  private async handle(method: P.Method, p: Record<string, never> & Record<string, unknown>): Promise<unknown> {
    // R22: this computer's agents carry their newest versions, and the other computers of the set answer what is
    // passed on to them by machineId (mock/agents-r22.ts).
    if (!this.r22 && (method === 'hello' || method === 'sync' || typeof p.machineId === 'string')) {
      this.r22 = await import('./agents-r22');
      this.r22.decorateSelf(this.w);
    }
    if (this.r22?.forOther(this.w, method, p)) return this.r22.there(this as never, method, p);
    const spendWhy = this.spendStop?.(method, p);
    if (spendWhy) throw new EngineError('conflict', spendWhy);
    // r17-terms: a guest watches and comments; the owner's agents are the owner's.
    if (this.opts.guest && (method === 'usage.reset' || TO_AGENTS.has(method) || (method === 'thread.update' && ['agentId', 'model', 'effort', 'fast', 'access'].some((k) => p[k] !== undefined)))) {
      throw new EngineError('unauthorized', `Only the owner of ${this.w.machines.find((m) => m.self)?.name ?? 'this computer'} can send to agents here: their plans are theirs. You can watch and comment.`);
    }
    // Round 26, lane boat: the built-in add-on boat (mock/boat.ts), with or without an add-ons scene.
    if (method.startsWith('addon.boat')) return (await import('./boat')).handle(this as never, method, p);
    if ((method.startsWith('addon') || (method === 'pending.answer' && String(p.id).startsWith('addp-'))) && this.has('addons')) return (await import('./addons')).handle(this as never, method, p);
    if (method === 'thread.comment') {
      const t = this.threads.get(p.id as string);
      if (!t) throw new EngineError('not-found', `no thread ${p.id}`);
      const text = String(p.text ?? '').trim();
      if (!text) throw new EngineError('bad-request', 'a comment needs words');
      this.notice(t, 'comment', { comment: { text, ...(this.opts.guest ? { from: 'Sam\u2019s phone', guest: true } : {}) } });
      return {};
    }
    switch (method) {
      case 'hello':
        this.said = true;
        return { engine: this.info() };
      case 'sync':
        this.synced = true;
        return this.snapshot();
      case 'agents.refresh':
        this.later(() => this.emit('agents', { agents: this.w.agents }), 0);
        return {};
      // SET.md: another computer's agents, as the Machines page asks (round 9). The stand-in's other computers have
      // its own agents but the first two ready; one that is offline answers as the engine does.
      case 'set.machine': {
        const m = this.w.machines.find((x) => x.id === p.machineId && !x.self);
        if (!m?.online) throw new EngineError('unavailable', 'That computer can’t be reached now.');
        return { agents: this.w.agents.filter((a) => a.id !== 'fake' && !a.bot).map((a, i) => (i < 2 ? a : { ...a, installed: false })) };
      }
      case 'usage.reset': {
        const u = this.w.usage.find(u => u.agentId === p.agentId);
        if (!u?.resetTickets || u.resetTickets.revision !== p.revision || !u.resetTickets.count)
          throw new EngineError('conflict', 'No matching ticket.');
        const w = u.windows.find(w => w.usedPct >= 100);
        if (!w) throw new EngineError('conflict', 'No eligible limit needs a reset.');
        w.usedPct = 0;
        const count = u.resetTickets.count - 1;
        u.resetTickets = count ? { count, revision: 'demo-' + count } : undefined;
        this.emit('usage', { usage: this.w.usage });
        return {};
      }
      case 'usage.refresh':
        this.later(() => this.emit('usage', { usage: this.w.usage }), 0);
        return {};
      // PROTOCOL-2.md, the day's tallies (POLISH.md 20), in mock/day.ts.
      case 'inbox.day':
        return (await import('./day')).day(this.threads.values(), this.now());
      // NOTIFY.md: the person's choices; this mock raises no alerts.
      case 'alerts.get':
        return { settings: this.alertSettings };
      case 'alerts.set': {
        const q = p as unknown as P.AlertsSetParams;
        const n = this.alertSettings;
        const quiet = q.quiet === null ? undefined : (q.quiet ?? n.quiet);
        if (quiet && (quiet.from === quiet.to || quiet.from > 1439 || quiet.to > 1439)) throw new EngineError('bad-request', 'quiet hours');
        if (q.phoneIdleMinutes !== undefined && ![1, 2, 5, 10].includes(q.phoneIdleMinutes)) throw new EngineError('bad-request', 'idle delay');
        this.alertSettings = { alwaysPhone: q.alwaysPhone ?? n.alwaysPhone, phoneIdleMinutes: q.phoneIdleMinutes ?? n.phoneIdleMinutes, kinds: { ...n.kinds, ...q.kinds }, ...(quiet ? { quiet } : {}), paused: q.paused ?? n.paused };
        this.emit('alerts', { settings: this.alertSettings });
        return { settings: this.alertSettings };
      }
      case 'project.add':
        return this.doProjectAdd(p as unknown as P.Params<'project.add'>);
      case 'project.update': {
        const q = p as unknown as P.Params<'project.update'>;
        const pr = this.w.projects.find((x) => x.id === q.id);
        if (!pr) throw new EngineError('not-found', q.id);
        if (q.name !== undefined) pr.name = q.name;
        if (q.color !== undefined) pr.color = q.color;
        if (q.order !== undefined) pr.order = q.order;
        // GITHUB.md (SHELL-49): owner/name, or "" for the remote's.
        if (q.repo !== undefined) (await import('./github')).setRepo(pr, q.repo);
        this.emit('project', { project: pr });
        return {};
      }
      case 'project.remove': {
        const q = p as unknown as P.Params<'project.remove'>;
        const k = this.w.projects.findIndex((x) => x.id === q.id);
        if (k < 0) throw new EngineError('not-found', q.id);
        this.w.projects.splice(k, 1);
        this.emit('project.gone', { id: q.id });
        for (const t of this.threads.values())
          if (t.shell.projectId === q.id) {
            delete t.shell.projectId;
            this.touch(t, false);
          }
        return {};
      }
      case 'thread.create':
        if (p.worktree || p.attachments) return (await this.loadWork()).create(this, p as never);
        return this.create(p as unknown as P.Params<'thread.create'>);
      case 'thread.open': {
        const t = this.thread(p.id as string);
        this.opened.add(t.shell.id);
        const lim = (p.limit as number | undefined) ?? 200;
        // As the engine: at most 500 at once.
        if (this.has('paging') && (lim < 1 || lim > 500)) throw new EngineError('bad-request', 'limit is 1 to 500');
        const d = clone(this.detail(t, lim));
        if (t.shell.unread) {
          t.shell.unread = false;
          this.emit('shell', { thread: t.shell });
          d.shell.unread = false;
        }
        return d;
      }
      case 'thread.close': {
        const t = this.thread(p.id as string);
        this.opened.delete(p.id as string);
        // Round 9: its reply was seen, for Settings' autoArchive (mock/filing.ts).
        if (this.w.settings?.autoArchive || this.w.settings?.autoDone) await (await import('./filing')).seen(this as never, t);
        return {};
      }
      case 'folder.rename':
        return (await import('./filing')).folderRename(this as never, p as unknown as P.Params<'folder.rename'>);
      case 'thread.step': {
        const entry = this.thread(p.id as string).entries.find(e => e.id === p.entryId);
        const step = entry?.type === 'agent' && entry.steps.find(s => s.id === p.stepId);
        if (!step) throw new EngineError('not-found', 'No such step');
        return clone(step);
      }
      case 'thread.entries': {
        const t = this.thread(p.id as string);
        const lim = p.limit as number;
        if (!this.has('paging')) throw new EngineError('bad-request', 'paging');
        if (lim < 1 || lim > 500) throw new EngineError('bad-request', 'limit');
        const k = t.entries.findIndex((e) => e.id === p.before);
        if (k < 0) throw new EngineError('not-found', String(p.before));
        return { entries: t.entries.slice(Math.max(0, k - lim), k), more: k - lim > 0 };
      }
      case 'thread.send':
        if (p.at !== undefined || p.attachments) return (await this.loadWork()).send(this, this.thread(p.id as string), p as never);
        return this.send(this.thread(p.id as string), p.text as string, p.mentions as P.Mention[] | undefined);
      case 'thread.stop':
        this.stop(this.thread(p.id as string));
        return {};
      case 'thread.retry': {
        const t = this.thread(p.id as string);
        if (t.shell.run !== 'failed' && t.shell.run !== 'idle') throw new EngineError('conflict', 'running');
        this.retry(t);
        return {};
      }
      case 'thread.update': {
        const t = this.thread(p.id as string);
        // Round 9: archive, tags and folder (mock/filing.ts), checked before the rest.
        const filing = 'archived' in p || 'tags' in p || 'folder' in p || (p.done === true && this.w.settings?.autoArchive) ? await import('./filing') : null;
        filing?.update(this as never, t, p as unknown as P.ThreadUpdateParams);
        this.update(t, p as unknown as P.ThreadUpdateParams);
        if (p.done === true) filing?.due(this as never);
        return {};
      }
      case 'thread.unqueue': {
        const t = this.thread(p.id as string);
        const k = t.queue.findIndex((q) => q.id === p.queuedId);
        if (k < 0) throw new EngineError('not-found', String(p.queuedId));
        t.queue.splice(k, 1);
        this.queueChanged(t);
        return {};
      }
      case 'thread.delete': {
        const t = this.thread(p.id as string);
        const r = this.runs.get(t.shell.id);
        if (r) this.abort(r);
        this.runs.delete(t.shell.id);
        this.threads.delete(t.shell.id);
        this.opened.delete(t.shell.id);
        this.emit('shell.gone', { id: t.shell.id });
        this.countWorking();
        return {};
      }
      case 'pending.answer':
        if(p.fileAnswers) p.answers=p.fileAnswers;
        this.answer(p as unknown as P.AnswerRequestParams & P.AnswerQuestionParams & P.AnswerSecretParams);
        return {};
      case 'review.get': {
        const t = this.thread(p.threadId as string);
        // The diff's reader loads with the first review asked for (lane fix: the first script's cap).
        return this.review(t, (await import('./diff')).lineCount);
      }
      case 'review.lines': {
        const q = p as unknown as P.Params<'review.lines'>;
        const t = this.thread(q.threadId);
        const f = t.files.find((x) => x.path === q.path);
        if (!f) throw new EngineError('not-found', q.path);
        if (q.limit > 2000 || q.limit < 1 || q.from < 0) throw new EngineError('bad-request', 'limit');
        const page = (await import('./diff')).slice(f, q.from, q.limit);
        // What each hunk has staged (review-stage, mock/review-git.ts), when anything is.
        return f.staged ? { ...page, staged: (await import('./review-git')).stagedOf(f, q.from, page.lines) } : page;
      }
      case 'review.viewed': {
        const q = p as unknown as P.Params<'review.viewed'>;
        const t = this.thread(q.threadId);
        const f = t.files.find((x) => x.path === q.path);
        if (!f) throw new EngineError('not-found', q.path);
        f.viewed = q.viewed;
        return {};
      }
      case 'review.send':
        return this.doReviewSend(this.thread(p.threadId as string), p as unknown as P.Params<'review.send'>);
      case 'pair':
        return this.doPair(p as unknown as P.Params<'pair'>);
      case 'device.leave':
        return {};
      case 'remote.get':
      case 'remote.set':
      case 'remote.pair.start':
      case 'remote.pair.cancel':
      case 'device.update':
      case 'device.remove':
        if (this.opts.client) throw new EngineError('unauthorized', 'local only');
        return this.doRemote(method, p as unknown as Record<string, unknown>);
    }
    if (method.startsWith('agent.') && !method.startsWith('agent.env') && this.has('agent-setup')) return (await import('./agentsetup')).handle(this as never, method, p);
    if ((method.startsWith('health.') || method.startsWith('backup.') || method === 'engine.restart' || method === 'cli.path') && this.has('health')) return (await import('./health')).handle(this as never, method, p);
    if (method.startsWith('update.') && this.has('updates')) return (await import('./updates')).handle(this as never, method, p);
    if (method.startsWith('terminal.') && this.has('terminal')) return (await import('./term')).handle(this as never, method, p);
    // PROJECTS.md: in mock/projects.ts (the Run key's terminal in mock/term.ts), loaded when first asked for.
    if (method === 'project.run' && this.has('project-scripts')) return (await import('./term')).script(this as never, p);
    if ((MOVES.has(method) || (method === 'project.jobStop' && String(p.id).startsWith('pjmv'))) && this.has('project-move')) return (await import('./project-move')).handle(this as never, method, p);
    if (PROJECTS.has(method) && this.has(method.startsWith('project.grant') ? 'project-grants' : method === 'project.scripts' || method === 'project.suggested' ? 'project-scripts' : 'project-new')) return (await import('./projects')).handle(this as never, method, p);
    if (method.startsWith('preview.') && this.has('preview')) return (await import('./preview')).handle(this as never, method, p);
    if (method.startsWith('computer.') && this.has('computer-use')) return (await import('./computer')).handle(this as never, method, p);
    if (method.startsWith('mcp.') && this.has('mcp-servers')) return (await import('./tools')).handle(this as never, method, p);
    // CHANNELS.md: in mock/channels.ts, loaded when first asked for.
    if ((method.startsWith('channel.') || method.startsWith('hook.') || method === 'bot.repos') && this.has('bot-channels')) return (await import('./channels')).handle(this as never, method, p, (this as unknown as { bots?: { list: P.Bot[] } }).bots?.list ?? []);
    if ((method.startsWith('cloud.') || method.startsWith('machine.')) && this.has('cloud')) return (await import('./cloud')).handle(this as never, method, p as never);
    if (method.startsWith('import.') && this.has('import')) return (await import('./import')).handle(this as never, method, p);
    if (method.startsWith('theme.') && this.has('themes')) return (await import('./themes')).handle(this as never, method, p);
    if (method.startsWith('pet.') && this.has('pets')) return (await import('./pets')).handle(this as never, method, p);
    if ((method.startsWith('side.') || method === 'thread.gist') && this.has('side-chats')) return (await import('./side')).handle(this as never, method, p);
    // BOTS.md: in mock/bots.ts, loaded when first asked for.
    if ((method.startsWith('bots.') || method.startsWith('bot.')) && this.has('bots')) return (await import('./bots')).handle(this as never, method, p);
    // ICONS.md: the demo's icons and the method that changes one, loaded when first asked for.
    if ((method === 'project.icon' || method === 'project.iconSet') && this.has('project-icons')) return (await import('./icons')).handle(this as never, method, p);
    // PUSH.md: which devices get pushes, loaded when first asked for.
    if (method.startsWith('push.') && this.has('push')) return (await import('./push')).handle(this as never, method, p);
    if (method === 'thread.file' && this.has('reply-files')) return (await import('./reply')).file(this as never, p);
    if (((method.startsWith('files.') && method !== 'files.search') || method.startsWith('paths.')) && this.has('files-panel')) return (await import('./files')).handle(this as never, method, p);
    if ((method === 'review.board' || method === 'review.link') && this.has('review-board')) return (await import('./review-board')).handle(this as never, method, p);
    if ((method === 'review.revert' || method === 'review.stage') && this.has(method === 'review.revert' ? 'review-revert' : 'review-stage')) return (await import('./review-git')).handle(this as never, method, p);
    if (method.startsWith('spend.') && this.has('spend')) return (await import('./spend')).handle(this, method, p);
    // gh.status alone, without the rest of the demo's GitHub (Settings → Devices asks it as it opens).
    if (method === 'gh.status' && this.has('github')) return (await import('./gh-status')).ghStatus(this.w);
    if (((method.startsWith('git.') && !WORK.has(method)) || method.startsWith('gh.') || method === 'pr.watch') && this.has('github')) return (await import('./github')).handle(this as never, method, p);
    if (WORK.has(method)) return (await this.loadWork()).handle(this, method, p);
    // JOIN.md: the account, and Lumen's relay that comes with it, in mock/account.ts.
    if ((method.startsWith('account.') || method === 'remote.lumenRelay' || method === 'remote.relay.new') && this.opts.account) return (await import('./account')).handle(this as never, method, p);
    // Schedules (SCHEDULES.md), loaded when first used: the app's first list, at connect (for the sidebar's count), is
    // answered here with none, so a computer's first script does not carry them; the data set's schedules are made at
    // the next list, which Schedules asks for when it opens.
    if (method.startsWith('schedule') && this.has('schedules')) {
      if (method === 'schedule.list' && !this.schedulesAsked) {
        this.schedulesAsked = true;
        return { schedules: [], paused: false };
      }
      return (await import('./schedules')).handle(this as never, method, p);
    }
    // A project's memory (MEMORY.md) goes through mock/settings.ts, which loads mock/memory.ts.
    if ((SETTINGS.has(method) || method.startsWith('memory.')) && this.has('settings')) {
      if (['acp.put', 'acp.remove', 'instance.put', 'instance.remove', 'programs.find'].includes(method) && this.opts.client) throw new EngineError('unauthorized', 'local only');
      return (await import('./settings')).handle(this as never, method, p);
    }
    throw new EngineError('bad-request', method);
  }
  private schedulesAsked = false;
  private loadWork() {
    return (this.work ??= import('./work'));
  }

  // ---------- other devices (REMOTE.md) ----------
  private pairTimer: ReturnType<typeof setTimeout> | undefined;
  private expiryTimer: ReturnType<typeof setTimeout> | undefined;
  private code = '';
  /** @internal for ./work: the remote listener on or off. */
  setRemoteListening(on: boolean) {
    this.setListening(on);
  }
  /** @internal */
  remoteChanged() {
    this.emit('remote', { remote: this.w.remote });
  }
  private clearPairing() {
    delete this.w.remote.pairing;
    this.code = '';
    for (const h of [this.pairTimer, this.expiryTimer]) if (h) {
      clearTimeout(h);
      this.timers.delete(h);
    }
    this.pairTimer = this.expiryTimer = undefined;
  }
  private setListening(on: boolean) {
    const r = this.w.remote;
    r.enabled = on;
    if (r.relay) r.relay.reach = on ? 'online' : 'off';
    if (on) {
      r.port = 47611;
      if (!r.addresses.length) r.addresses = ['192.168.1.20:47611', 'mac-mini.local:47611'];
    } else {
      delete r.port;
      r.addresses = [];
      for (const d of r.devices) if (d.online) {
        d.online = false;
        d.lastSeenAt = this.now();
      }
      this.clearPairing();
    }
  }
  private doRemote(method: P.Method, q: Record<string, unknown>): unknown {
    const r = this.w.remote;
    switch (method) {
      case 'remote.get':
        return r;
      case 'remote.set': {
        // A relay's address is round 2's part of the mock, loaded when first used (not in the first script).
        let changed = false;
        if (typeof q.relay === 'string') return (this.work ??= import('./work')).then((m) => m.relaySet(this, r, q.relay as string, q.enabled as boolean | undefined));
        if (typeof q.enabled === 'boolean' && r.enabled !== q.enabled) {
          this.setListening(q.enabled);
          changed = true;
        }
        if (changed) this.remoteChanged();
        return r;
      }
      case 'remote.pair.start': {
        this.clearPairing();
        if (!r.enabled) this.setListening(true);
        const b32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
        const b64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_';
        const pick = (set: string, n: number) => Array.from({ length: n }, () => set[Math.floor(Math.random() * set.length)]).join('');
        this.code = pick(b32, 26);
        const expiresAt = this.now() + 10 * 60_000;
        r.pairing = { link: `lumen-community://pair?v=1&a=${r.addresses.join(',')}&f=${pick(b64, 43)}&c=${this.code}${r.relay ? `&r=${r.relay.address}&h=${r.relay.hostId}` : ''}`, expiresAt };
        this.expiryTimer = this.later(() => {
          this.clearPairing();
          this.remoteChanged();
        }, 10 * 60_000);
        // In the demo a phone pairs by itself a few seconds after the code is shown.
        if (!this.opts.still) this.pairTimer = this.later(() => this.simulatePair('Pixel 9a'), 6000 * this.opts.speed);
        this.remoteChanged();
        return r;
      }
      case 'remote.pair.cancel':
        if (r.pairing) {
          this.clearPairing();
          this.remoteChanged();
        }
        return r;

      case 'device.update': {
        const d = r.devices.find((x) => x.id === q.id);
        if (!d) throw new EngineError('not-found', String(q.id));
        d.name = String(q.name);
        this.remoteChanged();
        return {};
      }
      case 'device.remove': {
        const k = r.devices.findIndex((x) => x.id === q.id);
        if (k < 0) throw new EngineError('not-found', String(q.id));
        r.devices.splice(k, 1);
        this.remoteChanged();
        return {};
      }
    }
    return {};
  }
  private doPair(q: P.Params<'pair'>) {
    if (!this.code || q.code !== this.code) throw new EngineError('unauthorized', 'code');
    const d = this.simulatePair(q.device.name, q.device.os);
    return { token: 'mock-device-token', deviceId: d.id, machineName: this.w.machines.find((m) => m.self)?.name ?? '', engine: this.info() };
  }
  /** CLOUD.md: a scene of Cloud for the checkers and the pictures (mock/cloud.ts `seed`). */
  async cloudSeed(scene: string): Promise<void> {
    (await import('./cloud')).seed(this as never, scene);
  }

  /** A phone pairs with the code that is showing (the demo, and the checkers). */
  simulatePair(name: string, os: P.DeviceOs = 'android') {
    const now = this.now();
    const d: P.Device = { id: uid('d'), name, os, pairedAt: now, lastSeenAt: now, online: true, pq: true, pqSeen: true };
    this.clearPairing();
    this.w.remote.devices.push(d);
    this.remoteChanged();
    return d;
  }
  /** A paired device connects or goes away (the checkers). */
  simulateOnline(id: string, online: boolean) {
    const d = this.w.remote.devices.find((x) => x.id === id);
    if (!d || d.online === online) return;
    d.online = online;
    d.lastSeenAt = this.now();
    this.remoteChanged();
  }

  // ---------- projects ----------
  private doProjectAdd(q: P.Params<'project.add'>) {
    const path = q.path.trim().replace(/[\\/]+$/, '');
    if (!path) throw new EngineError('bad-request', 'path');
    if (this.w.projects.some((x) => x.path === path)) throw new EngineError('conflict', 'already a project');
    const name = q.name?.trim() || path.split(/[\\/]/).pop() || path;
    const project: P.Project = {
      id: uid('p'),
      name,
      path,
      machineId: this.w.machineId,
      color: COLORS[this.w.projects.length % COLORS.length],
      order: Math.max(0, ...this.w.projects.map((x) => x.order)) + 1,
      isGit: true,
      branch: 'main',
      working: 0,
    };
    this.w.projects.push(project);
    this.emit('project', { project });
    return { project };
  }
  private countWorking() {
    for (const pr of this.w.projects) {
      const n = [...this.threads.values()].filter((t) => t.shell.projectId === pr.id && t.shell.run === 'working').length;
      if (n !== pr.working) {
        pr.working = n;
        this.emit('project', { project: pr });
      }
    }
  }

  // ---------- threads ----------
  private touch(t: MockThread, work = true) {
    t.shell.updatedAt = this.now();
    this.emit('shell', { thread: t.shell });
    if (work) this.countWorking();
  }
  private entry(t: MockThread, e: P.Entry) {
    // Checkpoints: the files as they were just before a message runs, in a git project.
    if (e.type === 'user' && !e.checkpoint && this.has('checkpoints') && this.w.projects.find((x) => x.id === t.shell.projectId)?.isGit) {
      e.checkpoint = uid('cp');
      (t.cps ??= new Map()).set(e.checkpoint, clone(t.files));
    }
    const k = t.entries.findIndex((x) => x.id === e.id);
    if (k >= 0) t.entries[k] = e;
    else t.entries.push(e);
    this.emit('entry', { threadId: t.shell.id, entry: e });
  }
  private notice(t: MockThread, notice: P.NoticeKind, extra: Partial<P.NoticeEntry> = {}) {
    this.entry(t, { type: 'notice', id: uid('n'), at: this.now(), notice, ...extra });
  }
  private create(q: P.Params<'thread.create'>) {
    const ag = this.w.agents.find((a) => a.id === q.agentId);
    if (!ag) throw new EngineError('not-found', q.agentId);
    if (!ag.installed || ag.problem) throw new EngineError('unavailable', q.agentId);
    if (q.projectId && !this.w.projects.some((x) => x.id === q.projectId)) throw new EngineError('not-found', q.projectId);
    const text = q.text.trim();
    if (!text) throw new EngineError('bad-request', 'text');
    const now = this.now();
    const id = uid('t');
    const project = this.w.projects.find((x) => x.id === q.projectId);
    const t: MockThread = {
      shell: blankShell(
        id,
        {
          agentId: q.agentId,
          machineId: this.w.machineId,
          ...(q.projectId ? { projectId: q.projectId } : {}),
          ...(q.model ? { model: q.model } : ag.defaultModel ? { model: ag.defaultModel } : {}),
          ...(q.fast && q.model ? { fastModels: [q.model] } : {}),
          ...(q.effort ? { effort: q.effort } : {}),
          access: q.access,
          ...(project?.branch ? { branch: project.branch } : {}),
          title: titleFrom(text),
        },
        now,
      ),
      entries: [],
      pending: [],
      queue: [],
      files: [],
      allowed: new Set(),
    };
    this.nameDue.add(id);
    this.threads.set(id, t);
    this.emit('shell', { thread: t.shell });
    this.entry(t, { type: 'user', id: uid('u'), at: now, text });
    this.helperAsked(t, text);
    this.start(t, generic(text, project?.name), true);
    return { threadId: id };
  }
  private send(t: MockThread, text: string, mentions?: P.Mention[]) {
    text = text.trim();
    if (!text) throw new EngineError('bad-request', 'text');
    // r20-mentions: kept as the engine keeps them, a project's reach set (here, on another computer, or gone). The
    // helpers a model mention starts are the engine's (crates/lumen-engine/tests/mentions_r20.rs); a checker gives the
    // stand-in a helper's card by hand, as r19spawn does.
    const ms = mentions?.length && this.has('mentions-typed') ? mentions.map((m) => (m.kind === 'project' ? { ...m, reach: ((p) => (!p ? 'gone' : p.machineId === t.shell.machineId ? 'read' : 'away'))(this.w.projects.find((x) => x.id === m.projectId)) as P.Mention['reach'] } : m)) : undefined;
    (this as unknown as { sentMentions?: P.Mention[][] }).sentMentions = [...((this as unknown as { sentMentions?: P.Mention[][] }).sentMentions ?? []), mentions ?? []];
    if (t.shell.run === 'working' || t.shell.run === 'waiting') {
      t.queue.push({ id: uid('q'), at: this.now(), text, ...(ms ? { mentions: ms } : {}) });
      this.queueChanged(t);
      return { queued: true };
    }
    this.entry(t, { type: 'user', id: uid('u'), at: this.now(), text, ...(ms ? { mentions: ms } : {}) });
    this.helperAsked(t, text);
    if (t.shell.done) t.shell.done = false;
    // Round 9: a message to an archived thread brings it back.
    if (t.shell.archived) delete t.shell.archived;
    this.start(t, this.sideActs?.(t, text) ?? generic(text, this.w.projects.find((x) => x.id === t.shell.projectId)?.name), true);
    return { queued: false };
  }
  private queueChanged(t: MockThread) {
    t.shell.queued = t.queue.length;
    this.emit('queue', { threadId: t.shell.id, queue: t.queue });
    this.touch(t, false);
  }
  private retry(t: MockThread) {
    this.notice(t, 'retried');
    const last = [...t.entries].reverse().find((e): e is P.UserEntry => e.type === 'user');
    this.start(t, t.resume ?? generic(last?.text ?? '', undefined), true);
  }
  private update(t: MockThread, q: P.ThreadUpdateParams) {
    const s = t.shell;
    if (q.agentId !== undefined) {
      // As the engine: an unknown agent is a bad request, one that is not installed is unavailable.
      const ag = this.w.agents.find((a) => a.id === q.agentId);
      if (!ag) throw new EngineError('bad-request', q.agentId);
      if (!ag.installed) throw new EngineError('unavailable', q.agentId);
    }
    // r12-activity, as the engine: what the thread was on, for a change's "from → to"; no model of its own is its
    // agent's default.
    const dm = (a: string) => this.w.agents.find((x) => x.id === a)?.defaultModel;
    const was = { agent: s.agentId, model: s.model ?? dm(s.agentId), effort: s.effort, said: t.entries.length > 0 };
    const moved = q.agentId !== undefined && q.agentId !== s.agentId;
    if (q.agentId !== undefined && q.agentId !== s.agentId) {
      if (s.run === 'working' || s.run === 'waiting') throw new EngineError('conflict', 'working');
      // Changing the agent clears the model and the effort: the new agent's own are used.
      delete s.fastModels;
      s.agentId = q.agentId;
      delete s.model;
      delete s.effort;
      const model = q.model || dm(q.agentId);
      this.notice(t, 'agent-changed', { agentId: q.agentId, fromAgentId: was.agent, ...(was.model ? { fromModel: was.model } : {}), ...(model ? { model } : {}) });
    }
    if (q.title !== undefined) {
      s.title = q.title.trim();
      this.titledByHand.add(s.id);
    }
    if (q.access !== undefined && s.sideOf && s.sideOf.kind !== 'chat') throw new EngineError('conflict', 'This side thread has a fixed access level.');
    if (q.access !== undefined && q.access !== s.access) {
      const from = s.access;
      s.access = q.access;
      // AGENTS-11: the demo agent reads the level at every step, so a change reaches a reply that works now.
      this.notice(t, 'access-changed', { access: q.access, fromAccess: from, ...(s.run === 'working' || s.run === 'waiting' ? { applies: 'now' as const } : {}) });
    }
    // "" goes back to the agent's own.
    if (q.model !== undefined) {
      if (q.model) s.model = q.model;
      else delete s.model;
      const now = s.model ?? dm(s.agentId);
      if (!moved && was.said && now && now !== was.model) this.notice(t, 'model-changed', { agentId: s.agentId, ...(was.model ? { fromModel: was.model } : {}), model: now });
    }
    if (q.fast !== undefined) {
      const model = s.model ?? dm(s.agentId);
      if (model) s.fastModels = [...(s.fastModels ?? []).filter(m => m !== model), ...(q.fast ? [model] : [])];
    }
    if (q.effort !== undefined) {
      if (q.effort) s.effort = q.effort;
      else delete s.effort;
      if (!moved && was.said && s.effort && s.effort !== was.effort) this.notice(t, 'effort-changed', { agentId: s.agentId, ...(was.effort ? { fromEffort: was.effort } : {}), effort: s.effort });
    }
    if (q.done !== undefined) {
      if (q.done !== s.done) {
        t.doneAt = q.done ? this.now() : undefined;
        if (!q.done) Object.assign(t, { unarchivedAt: this.now() });
      }
      s.done = q.done;
    }
    if (q.pinned !== undefined) s.pinned = q.pinned;
    if (q.lumenTools !== undefined) s.lumenTools = q.lumenTools;
    if (q.memory !== undefined) s.memoryOff = q.memory ? undefined : true;
    if (q.unread !== undefined) s.unread = q.unread;
    if (q.draft !== undefined) t.draft = q.draft || undefined;
    if (q.snoozedUntil !== undefined) {
      if (!q.snoozedUntil || q.snoozedUntil <= this.now()) delete s.snoozedUntil;
      else {
        s.snoozedUntil = q.snoozedUntil;
        const at = q.snoozedUntil;
        // The engine wakes it; a long snooze is checked again later.
        this.later(() => {
          if (s.snoozedUntil === at) {
            delete s.snoozedUntil;
            this.touch(t, false);
          }
        }, Math.min(2 ** 31 - 1, at - this.now()));
      }
    }
    if (q.draft === undefined || Object.keys(q).length > 2) this.touch(t, false);
  }
  private stop(t: MockThread) {
    // R25-WAKE.md: her Stop on an idle thread still means no wake for the helpers it started.
    if (!this.runs.has(t.shell.id) && t.shell.run !== 'waiting' && t.shell.run !== 'working' && (this.wakeDue.has(t.shell.id) || this.wakeReady.has(t.shell.id) || t.shell.waitingOn?.agents)) {
      this.helperAfter(t, 'stopped');
      t.shell.attention = { kind: 'stopped', at: this.now() };
      this.touch(t);
    }
    const r = this.runs.get(t.shell.id);
    if (r) this.abort(r);
    else if (t.shell.run === 'waiting' || t.shell.run === 'working') this.finishRun(t, 'stopped');
  }
  private abort(r: Run) {
    r.stopped = true;
    r.wake.forEach((f) => f());
    r.wake.clear();
  }

  private answer(q: P.AnswerRequestParams & P.AnswerQuestionParams & P.AnswerSecretParams) {
    let t: MockThread | undefined, pd: P.Pending | undefined;
    for (const x of this.threads.values()) {
      pd = x.pending.find((y) => y.id === q.id);
      if (pd) {
        t = x;
        break;
      }
    }
    if (!t || !pd) throw new EngineError('conflict', 'already answered or withdrawn');
    if (pd.type === 'request' && !q.decision) throw new EngineError('bad-request', 'decision');
    if (q.access !== undefined && (pd.type !== 'request' || q.decision !== 'allow')) throw new EngineError('bad-request', 'a level comes only with an allow');
    if (pd.type === 'question' && !q.skip) checkAnswers(pd, q);
    const a: Answer = { decision: q.decision, scope: q.scope, choiceId: q.choiceId, text: q.text, note: q.note, access: q.access, answers: q.answers, skip: q.skip, secret: q.secret };
    const r = this.runs.get(t.shell.id);
    if (r?.answer) r.answer(a);
    else {
      // A pending from the data set, with no run waiting on it: settle it and run what comes after.
      this.settle(t, pd, a);
      this.preAnswers.set(t.shell.id, a);
      if (t.resume) this.start(t, t.resume, false);
      else this.finishRun(t, 'done');
    }
  }
  /** The pending leaves, the thread works again. */
  private settle(t: MockThread, pd: P.Pending, a: Answer) {
    t.pending = t.pending.filter((x) => x.id !== pd.id);
    const outcome: P.PendingOutcome =
      pd.type === 'question' ? 'answered' : pd.type === 'secret' ? (a.secret ? 'answered' : 'denied') : a.decision === 'allow' ? 'allowed' : 'denied';
    // A level with an allow moves the thread there first, as the engine does (a plan approved to build, Full access).
    if (pd.type === 'request' && a.decision === 'allow' && a.access) this.update(t, { id: t.shell.id, access: a.access });
    this.emit('pending.gone', { threadId: t.shell.id, id: pd.id, outcome });
    if (pd.type === 'request' && a.decision === 'allow' && a.scope && a.scope !== 'once' && pd.tool !== 'plan') t.allowed.add(pd.command ?? pd.path ?? pd.url ?? '');
    if (pd.type === 'question' && !a.skip) this.entry(t, { type: 'user', id: uid('u'), at: this.now(), text: answerWords(pd, a) });
    // A Deny's words, where the agent's own answer cannot carry them, go as the person's next message (PROTOCOL.md).
    if (pd.type === 'request' && a.decision === 'deny' && a.note?.trim() && !['claude', 'fake'].includes(t.shell.agentId))
      this.entry(t, { type: 'user', id: uid('u'), at: this.now(), text: a.note.trim() });
    t.shell.run = 'working';
    t.shell.attention = { kind: 'working', at: this.now(), startedAt: this.now() };
    this.touch(t);
  }

  private review(t: MockThread, lineCount: (f: ReviewFileSpec) => number): P.Review {
    // The time its agents worked, summed over the replies that ended (polish 27), as the engine sums it.
    const worked = t.entries.reduce<number | undefined>((n, e) => (e.type === 'agent' && e.workedMs !== undefined ? (n ?? 0) + e.workedMs : n), undefined);
    return {
      threadId: t.shell.id,
      base: 'HEAD',
      files: t.files.map((f) => ({
        path: f.path,
        status: f.status ?? 'modified',
        ...(f.from ? { from: f.from } : {}),
        add: f.add,
        del: f.del,
        binary: !!f.binary,
        viewed: !!f.viewed,
        lines: lineCount(f),
        ...(f.staged ? { staged: f.staged } : {}),
      })),
      truncated: false,
      ...(worked !== undefined ? { workedMs: worked } : {}),
    };
  }
  private doReviewSend(t: MockThread, q: P.Params<'review.send'>) {
    if (!q.comments.length && !q.note?.trim()) throw new EngineError('bad-request', 'nothing to send');
    const parts = q.comments.map((c) => `${c.path}, line ${c.line}: ${c.text}`);
    if (q.note?.trim()) parts.unshift(q.note.trim());
    const text = parts.join('\n\n');
    if (t.shell.run === 'working' || t.shell.run === 'waiting') {
      t.queue.push({ id: uid('q'), at: this.now(), text });
      this.queueChanged(t);
      return {};
    }
    this.entry(t, { type: 'user', id: uid('u'), at: this.now(), text });
    const first = t.files[0];
    this.start(
      t,
      [
        { t: 'think', ms: 500 },
        ...(first ? [{ t: 'read' as const, path: first.path, ms: 400 }] : []),
        { t: 'say', text: 'I have read your comments. Making those changes now.' },
        ...(first ? [{ t: 'edit' as const, path: first.path, add: 4, del: 1, ms: 900 }] : []),
        { t: 'say', text: '\n\nDone. The changes you asked for are in, and the tests still pass.' },
        { t: 'change', files: first ? [{ ...first, add: first.add + 4, del: first.del + 1, viewed: false }, ...t.files.slice(1)] : [] },
      ],
      true,
    );
    return {};
  }

  // ---------- runs ----------
  private sleep(r: Run, ms: number): Promise<void> {
    if (r.stopped) return Promise.reject(new Stopped());
    return new Promise((res, rej) => {
      const wake = () => rej(new Stopped());
      r.wake.add(wake);
      if (this.opts.still && !r.free) return; // held: only Stop ends it
      const h = this.later(() => {
        r.wake.delete(wake);
        res();
      }, ms * this.opts.speed);
      void h;
    });
  }
  private wait(r: Run): Promise<Answer> {
    if (r.stopped) return Promise.reject(new Stopped());
    return new Promise((res, rej) => {
      const wake = () => rej(new Stopped());
      r.wake.add(wake);
      r.answer = (a) => {
        r.wake.delete(wake);
        r.answer = undefined;
        res(a);
      };
    });
  }

  private current(t: MockThread): P.AgentEntry | undefined {
    const e = t.entries[t.entries.length - 1];
    return e && e.type === 'agent' && e.state === 'working' ? e : undefined;
  }

  private start(t: MockThread, acts: Act[], fresh: boolean) {
    const old = this.runs.get(t.shell.id);
    if (old) this.abort(old);
    const r: Run = { stopped: false, wake: new Set(), ...(t.shell.sideOf ? { free: true } : {}) };
    this.runs.set(t.shell.id, r);
    let e = fresh ? undefined : this.current(t);
    if (!e) {
      e = { type: 'agent', id: uid('a'), at: this.now(), agentId: t.shell.agentId, state: 'working', text: '', steps: [], ...(t.shell.model ? { model: t.shell.model } : {}), ...(t.shell.effort ? { effort: t.shell.effort } : {}) };
      this.entry(t, e);
    }
    const now = this.now();
    t.shell.run = 'working';
    if (fresh || t.shell.attention.kind !== 'working')
      t.shell.attention = { kind: 'working', at: now, startedAt: now, ...(t.shell.attention.kind === 'working' && t.shell.attention.detail ? { detail: t.shell.attention.detail } : {}) };
    this.touch(t);
    const entry = e;
    this.play(t, r, entry, acts).then(
      (res) => {
        if (this.runs.get(t.shell.id) === r) this.runs.delete(t.shell.id);
        if (!r.stopped) this.finishRun(t, res);
      },
      (err) => {
        if (this.runs.get(t.shell.id) === r) this.runs.delete(t.shell.id);
        if (err instanceof Stopped) {
          if (this.threads.has(t.shell.id) && !this.closed) this.finishRun(t, 'stopped');
        } else {
          console.error(err);
          this.finishRun(t, 'failed', { message: String(err) });
        }
      },
    );
  }

  private doing(t: MockThread, detail: string | undefined) {
    const a = t.shell.attention;
    if (a.kind !== 'working' || a.detail === detail) return;
    t.shell.attention = { ...a, ...(detail ? { detail } : {}) };
    if (!detail) delete t.shell.attention.detail;
    this.touch(t, false);
  }

  private async play(t: MockThread, r: Run, e: P.AgentEntry, acts: Act[]): Promise<'done' | 'failed'> {
    const tid = t.shell.id;
    const step = (s: Omit<P.Step, 'id' | 'startedAt'> & { id?: string }) => {
      const st: P.Step = { id: s.id ?? uid('s'), startedAt: this.now(), ...s } as P.Step;
      const k = e.steps.findIndex((x) => x.id === st.id);
      // r24-reply: as the engine, where it joined the reply's words, kept through its changes.
      if (this.w.order && !st.parent) st.textAt = k >= 0 ? e.steps[k].textAt : e.text.length;
      if (k >= 0) e.steps[k] = st;
      else e.steps.push(st);
      this.emit('step', { threadId: tid, entryId: e.id, step: st });
      return st;
    };
    const end = (st: P.Step, state: P.StepState, extra: Partial<P.Step> = {}) => {
      Object.assign(st, { state, ms: this.now() - st.startedAt }, extra);
      this.emit('step', { threadId: tid, entryId: e.id, step: st });
    };
    for (const a of acts) {
      switch (a.t) {
        case 'think': {
          const st = step({ kind: 'think', state: 'running' });
          await this.sleep(r, a.ms);
          end(st, 'ok');
          break;
        }
        case 'read': {
          this.doing(t, `read ${a.path}`);
          const st = step({ kind: 'read', state: 'running', path: a.path, ...(a.detail ? { detail: a.detail } : {}) });
          await this.sleep(r, a.ms);
          end(st, 'ok');
          break;
        }
        case 'search': {
          const st = step({ kind: 'search', state: 'running', detail: a.detail });
          await this.sleep(r, a.ms);
          end(st, 'ok');
          break;
        }
        case 'tool': {
          const st = step({ kind: 'tool', state: 'running', title: a.title, ...(a.detail ? { detail: a.detail } : {}) });
          await this.sleep(r, a.ms);
          end(st, 'ok');
          break;
        }
        case 'edit': {
          this.doing(t, `edit ${a.path}`);
          const st = step({ kind: a.write ? 'write' : 'edit', state: 'running', path: a.path, ...(a.detail ? { detail: a.detail } : {}) });
          await this.sleep(r, a.ms);
          end(st, 'ok', { add: a.add, ...(a.del ? { del: a.del } : {}) });
          break;
        }
        case 'say': {
          this.doing(t, undefined);
          // In batches of a few words, at most ~30 a second.
          const parts = a.text.match(/\S+\s*|\s+/g) ?? [];
          const per = a.words ?? 4;
          for (let i = 0; i < parts.length; i += per) {
            const append = parts.slice(i, i + per).join('');
            e.text += append;
            this.emit('entry.text', { threadId: tid, entryId: e.id, append });
            await this.sleep(r, 34);
          }
          break;
        }
        case 'flood': {
          const para = 'The agent writes a very long reply so the app can be measured while it streams. '.repeat(4) + '\n\n';
          let sent = 0;
          while (sent < a.chars) {
            let append = '';
            while (append.length < a.chunk) append += para;
            e.text += append;
            sent += append.length;
            this.emit('entry.text', { threadId: tid, entryId: e.id, append });
            await this.sleep(r, 34);
          }
          break;
        }
        case 'plan':
          e.plan = a.rows.map((x) => ({ ...x }));
          if (this.w.order) e.planAt ??= e.text.length;
          this.emit('plan', { threadId: tid, entryId: e.id, plan: e.plan, ...(e.planAt !== undefined ? { planAt: e.planAt } : {}) });
          break;
        case 'planState':
          if (e.plan?.[a.index]) {
            e.plan[a.index].state = a.state;
            this.emit('plan', { threadId: tid, entryId: e.id, plan: e.plan });
          }
          break;
        case 'wait':
          await this.sleep(r, a.ms);
          break;
        case 'change': {
          t.files = a.files.map((f) => ({ ...f }));
          this.emit('review', { threadId: tid });
          break;
        }
        case 'fail':
          return this.failWith(t, e, { message: a.message, ...(a.exit !== undefined ? { exitCode: a.exit } : {}), ...(a.log ? { log: a.log } : {}) });
        case 'ask': {
          let ans = this.preAnswers.get(tid);
          this.preAnswers.delete(tid);
          if (!ans) {
            const pd: P.QuestionPending = {
              type: 'question',
              id: uid('pq'),
              threadId: tid,
              at: this.now(),
              text: a.text,
              choices: a.choices.map((c, i) => ({ id: `c${i + 1}`, title: c.title, ...(c.detail ? { detail: c.detail } : {}) })),
              allowText: a.allowText ?? true,
              ...(a.multi ? { multi: true } : {}),
              ...(a.header ? { header: a.header } : {}),
              ...(a.more?.length ? { more: a.more } : {}),
            };
            this.raise(t, pd, a.text);
            ans = await this.wait(r);
            this.settle(t, pd, ans);
          }
          const idx = ans.choiceId ? Number(ans.choiceId.slice(1)) - 1 : -1;
          const then = a.then?.[idx] ?? a.then?.[-1] ?? [];
          const res = await this.play(t, r, e, then);
          if (res === 'failed') return res;
          break;
        }
        case 'run': {
          const ag = this.agentOf(t);
          // A step already running in the data set was allowed before; it carries on without asking.
          const asks = !a.stepId && (ag?.access[t.shell.access] ?? 'asks') === 'asks' && !t.allowed.has(a.command);
          let ans = this.preAnswers.get(tid);
          this.preAnswers.delete(tid);
          if (asks && !ans) {
            const pd: P.RequestPending = {
              type: 'request',
              id: uid('pr'),
              threadId: tid,
              at: this.now(),
              tool: 'run',
              command: a.command,
              ...(a.cwd ? { cwd: a.cwd } : {}),
              ...(a.reason ? { reason: a.reason } : {}),
              scopes: ['once', 'thread', 'project'],
            };
            this.raise(t, pd, a.command);
            ans = await this.wait(r);
            this.settle(t, pd, ans);
          }
          if (ans && ans.decision === 'deny') {
            step({ kind: 'run', state: 'denied', command: a.command, ...(a.cwd ? { cwd: a.cwd } : {}) });
            const res = await this.play(t, r, e, a.denied ?? [{ t: 'say', text: '\n\nYou said no, so I did not run it. The change is ready for you to check by hand.' }]);
            return res;
          }
          this.doing(t, a.command);
          const st = a.stepId ? (e.steps.find((x) => x.id === a.stepId) ?? step({ id: a.stepId, kind: 'run', state: 'running', command: a.command })) : step({ kind: 'run', state: 'running', command: a.command, ...(a.cwd ? { cwd: a.cwd } : {}), output: [] });
          st.output ??= [];
          for (let i = 0; i < a.lines.length; ) {
            await this.sleep(r, a.every ?? 260);
            const lines = a.lines.slice(i, i + 2);
            i += lines.length;
            st.output.push(...lines);
            if (st.output.length > 200) st.output.splice(0, st.output.length - 200);
            this.emit('step.output', { threadId: tid, entryId: e.id, stepId: st.id, lines });
          }
          await this.sleep(r, 200);
          const exit = a.exit ?? 0;
          end(st, exit === 0 ? 'ok' : 'failed', { exitCode: exit });
          if (exit !== 0) return this.failWith(t, e, { message: a.lines[a.lines.length - 1] ?? a.command, exitCode: exit, log: a.lines.slice(-12) });
          break;
        }
      }
    }
    return 'done';
  }
  private raise(t: MockThread, pd: P.Pending, detail: string) {
    t.pending.push(pd);
    this.emit('pending', { threadId: t.shell.id, pending: pd });
    t.shell.run = 'waiting';
    // A secret waits as a question waits (PROTOCOL.md, round 9).
    t.shell.attention = { kind: pd.type === 'secret' ? 'question' : pd.type, at: this.now(), pendingId: pd.id, detail, ...(pd.type === 'request' ? { tool: pd.tool } : {}) };
    if (!this.opened.has(t.shell.id)) t.shell.unread = true;
    this.touch(t);
  }
  private failWith(t: MockThread, e: P.AgentEntry, failure: P.Failure): 'failed' {
    e.failure = failure;
    return 'failed';
  }

  private finishRun(t: MockThread, how: 'done' | 'failed' | 'stopped', failure?: P.Failure) {
    if (!this.threads.has(t.shell.id)) return;
    const e = this.current(t);
    const now = this.now();
    // Anything still waiting is withdrawn.
    for (const pd of t.pending) this.emit('pending.gone', { threadId: t.shell.id, id: pd.id, outcome: 'withdrawn' });
    t.pending = [];
    if (e) {
      for (const st of e.steps) if (st.state === 'running') Object.assign(st, { state: how === 'stopped' ? 'stopped' : how === 'failed' ? 'failed' : 'ok', ms: now - st.startedAt });
      e.state = how === 'failed' ? 'failed' : how === 'stopped' ? 'stopped' : 'done';
      e.workedMs = now - e.at;
      if (how === 'failed' && !e.failure) e.failure = failure ?? { message: 'The agent stopped with an error.' };
      this.entry(t, e);
    }
    if (how === 'stopped') this.notice(t, 'stopped');
    const s = t.shell;
    if (how === 'failed') {
      s.run = 'failed';
      const f = e?.failure ?? failure;
      s.attention = { kind: 'failure', at: now, ...(f?.message ? { detail: f.message } : {}), ...(f?.exitCode !== undefined ? { exitCode: f.exitCode } : {}) };
    } else {
      s.run = 'idle';
      const changed = t.files.length > 0;
      if (changed) s.change = { files: t.files.length, add: t.files.reduce((n, f) => n + f.add, 0), del: t.files.reduce((n, f) => n + f.del, 0) };
      // A stopped run says so; a finished one says its first sentence, with or without changes.
      const said = e?.text ? { detail: firstSentence(e.text) } : {};
      s.attention = how === 'stopped' ? { kind: 'stopped', at: now } : changed ? { kind: 'review', at: now, ...said } : { kind: 'finished', at: now, ...said };
      // r23-inbox (the engine's naming.rs, as a stand-in): after its first reply a thread gets a short title.
      if (how !== 'stopped' && this.has('thread-names') && this.w.settings?.nameThreads !== false && !this.titledByHand.has(s.id) && this.nameDue.has(s.id)) {
        this.nameDue.delete(s.id);
        s.title = mockTitle(s.title);
      }
    }
    if (!this.opened.has(s.id)) s.unread = true;
    this.touch(t);
    this.afterRun?.(t);
    this.botEnded?.(t, e);
    this.spendEnded?.(t, e);
    // The next queued message goes in once the reply ends, not after a stop or a failure; one sent later waits for
    // its time.
    const k = how === 'done' ? t.queue.findIndex((q) => (q.sendAt ?? 0) <= this.now()) : -1;
    if (k >= 0) {
      const [q] = t.queue.splice(k, 1);
      this.queueChanged(t);
      this.entry(t, { type: 'user', id: uid('u'), at: this.now(), text: q.text, ...(q.attachments ? { attachments: q.attachments } : {}) });
      this.start(t, generic(q.text, undefined), true);
    }
    this.helperAfter(t, how);
  }

  // ---------- R25-WAKE.md: helpers report back by themselves ----------
  // The demo: a message that asks for a helper gets one (Codex) that ends a few seconds after the reply. Meanwhile
  // the thread waits on it (idle, attention working, waitingOn one agent); then a `helpers-told` notice leads a turn
  // of its own. News that comes while a turn works waits for that turn's end; after a Stop there is no wake.
  private wakeDue = new Set<string>();
  private wakeReady = new Set<string>();
  private wakeGen = new Map<string, number>();
  private helperAsked(t: MockThread, text: string) {
    if (this.has('helpers-wake') && /\bhelpers?\b/i.test(text)) this.wakeDue.add(t.shell.id);
  }
  private helperAfter(t: MockThread, how: 'done' | 'failed' | 'stopped') {
    const id = t.shell.id;
    if (how === 'stopped') {
      this.wakeGen.set(id, (this.wakeGen.get(id) ?? 0) + 1);
      this.wakeDue.delete(id);
      this.wakeReady.delete(id);
      if (t.shell.waitingOn) delete t.shell.waitingOn;
      return;
    }
    // Her queued message went in first: the news waits for that turn's end.
    if (this.runs.has(id)) return;
    if (this.wakeReady.delete(id)) return this.helperWake(t);
    if (!this.wakeDue.delete(id)) return;
    const now = this.now();
    t.shell.waitingOn = { agents: 1, since: now };
    t.shell.attention = { kind: 'working', at: now, startedAt: now };
    this.touch(t);
    const gen = this.wakeGen.get(id) ?? 0;
    this.later(() => {
      if (!this.threads.has(id) || (this.wakeGen.get(id) ?? 0) !== gen) return;
      if (t.shell.run === 'working' || t.shell.run === 'waiting') this.wakeReady.add(id);
      else this.helperWake(t);
    }, 3000 * (this.opts.speed ?? 1));
  }
  private helperWake(t: MockThread) {
    delete t.shell.waitingOn;
    const ag = this.w.agents.find((a) => a.id === t.shell.agentId)?.name ?? t.shell.agentId;
    this.notice(t, 'helpers-told', { agentId: t.shell.agentId, detail: `Codex finished. Lumen told ${ag}.`, helpers: [{ name: 'Codex', agentId: 'codex', model: 'GPT-5.6 Sol', outcome: 'finished' }] });
    this.start(t, [{ t: 'think', ms: 400 }, { t: 'say', text: 'Codex finished its look: the change holds, and it found nothing else to fix. Nothing more to do here.' }], true);
  }

  // ---------- for tests and the measurements ----------
  /** Streams a very long reply into a thread: chars in total, chunk characters per event. */
  flood(threadId: string, chars = 400_000, chunk = 2_000) {
    const t = this.thread(threadId);
    this.entry(t, { type: 'user', id: uid('u'), at: this.now(), text: 'Write it all out.' });
    const wasStill = this.opts.still;
    this.opts.still = false;
    this.start(t, [{ t: 'flood', chars, chunk }], true);
    this.opts.still = wasStill;
  }
  /** Ends every run now, so the engine is idle. */
  settleAll() {
    for (const r of this.runs.values()) this.abort(r);
  }
  get running() {
    return this.runs.size;
  }
}

/** As the engine: the first line that is not empty, at most 60 characters, cut at a word after the 20th. */
export function titleFrom(text: string) {
  const line = text.split('\n').map((l) => l.trim()).find((l) => l) ?? '';
  const chars = [...line];
  if (chars.length <= 60) return line;
  const cut = chars.slice(0, 60).join('');
  const i = cut.lastIndexOf(' ');
  return i > 20 ? cut.slice(0, i).replace(/[,.;:]+$/, '') : cut;
}

/** What a fake agent does with any message: read, say, edit, ask to run the tests, say again. */
export function generic(text: string, project: string | undefined): Act[] {
  const h = [...text].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 9973, 7);
  const files = ['src/store.ts', 'src/list.ts', 'src/row.ts', 'src/settings.ts', 'README.md'];
  const f1 = files[h % files.length],
    f2 = files[(h + 2) % files.length];
  const where = project ? ` in ${project}` : '';
  return [
    { t: 'think', ms: 500 },
    { t: 'read', path: f1, ms: 400 },
    { t: 'read', path: f2, ms: 300 },
    { t: 'say', text: `I read ${f1} and ${f2}${where}. ` },
    { t: 'edit', path: f1, add: 8 + (h % 20), del: h % 6, ms: 900 },
    {
      t: 'run',
      command: 'npm test',
      lines: ['> test', '> vitest run', '', ' ✓ tests/store.test.ts (12 tests)', ' ✓ tests/list.test.ts (7 tests)', '', ' Tests  19 passed (19)'],
      reason: 'I want to run the tests to check the change.',
    },
    { t: 'say', text: `The change is in ${f1}, and the tests pass.` },
    { t: 'change', files: [{ path: f1, add: 8 + (h % 20), del: h % 6 }] },
  ];
}

/** Round 9, lane cards: a question's answers checked as the engine checks them (`cards.rs` read_answers). */
function checkAnswers(pd: P.QuestionPending, q: P.AnswerQuestionParams) {
  const parts: P.QuestionPart[] = [pd, ...(pd.more ?? [])];
  const given: P.QuestionAnswer[] = q.answers ?? (parts.length > 1 ? [] : [{ choiceIds: q.choiceId !== undefined ? [q.choiceId] : [], text: q.text }]);
  if (given.length !== parts.length) throw new EngineError('bad-request', 'one answer for each question');
  parts.forEach((part, i) => {
    const a = given[i];
    const ids = a.choiceIds ?? [];
    if (!ids.length && !a.text?.trim()) throw new EngineError('bad-request', 'answer');
    if (ids.length > 1 && !part.multi) throw new EngineError('bad-request', 'one choice');
    if (!ids.length && !part.allowText) throw new EngineError('bad-request', 'words');
    if (ids.some((id) => !part.choices.some((c) => c.id === id))) throw new EngineError('bad-request', 'choice');
  });
}
/** The person's answer as their words in the conversation, as the engine writes it. */
function answerWords(pd: P.QuestionPending, a: Answer) {
  const parts: P.QuestionPart[] = [pd, ...(pd.more ?? [])];
  const given: P.QuestionAnswer[] = a.answers ?? [{ choiceIds: a.choiceId !== undefined ? [a.choiceId] : [], text: a.text }];
  const one = (part: P.QuestionPart, x: P.QuestionAnswer | undefined) =>
    [...(x?.choiceIds ?? []).map((id) => part.choices.find((c) => c.id === id)?.title ?? ''), ...(x?.text?.trim() ? [x.text.trim()] : [])].filter(Boolean).join(', ');
  return parts.length === 1 ? one(parts[0], given[0]) : parts.map((part, i) => `${part.header ?? part.text}: ${one(part, given[i])}`).join('\n');
}
