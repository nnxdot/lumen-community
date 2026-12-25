// Every sentence the app shows, in one module so it can be translated later (UI-RULES.md section 12).
// The engine sends facts; these functions word them. Plain words, sentence case, whole sentences,
// no dashes as punctuation, no brackets as punctuation, straight quotes, no emoji.
import { WUN } from './words-undo';
import type { Access, AccessApplies, AttentionKind, NoticeKind, RequestTool, Scope, Step, StepKind } from './protocol/types';
import { stepNow } from './words-inbox';
import { WWK } from './words-r25-wake';

const NF = new Intl.NumberFormat('en-GB');
export const n0 = (n: number) => NF.format(n);
/** Nav and rail badges cap at 99+; tabs show the full count. */
export const cap = (n: number) => (n > 99 ? '99+' : String(n));
export const plural = (n: number, one: string, many: string) => `${n0(n)} ${n === 1 ? one : many}`;
/** Join parts that exist with " · ". Never a dangling separator. */
export const dot = (...parts: (string | undefined | null | false)[]) => parts.filter((p): p is string => !!p && !!p.trim()).join(' · ');

export const ACCESS_NAME: Record<Access, string> = { plan: 'Plan', acceptEdits: 'Auto-edit', auto: 'Auto', fullAccess: 'Full access' };
export const accessName = (a: string) => ACCESS_NAME[a as Access] ?? a;

/** AGENTS-11: an access change, and when it reaches a reply that works (PROTOCOL.md "Access while a reply works"). */
const accessChanged = (level: string, agent: string, applies?: AccessApplies) =>
  ({
    now: `Moved to ${level}. ${agent} works at it from now.`,
    held: `Moved to ${level}. ${agent} can't switch while it works, so Lumen stops this reply at the first step ${level} doesn't allow.`,
    next: `Moved to ${level} from your next message. This reply goes on as it began.`,
  })[applies ?? ('' as AccessApplies)] ?? `Moved to ${level}.`;
/** A command or path as a notice quotes it: one short line (the step above it shows it whole). */
const quoteShort = (s: string) => {
  const one = s.replace(/\s+/g, ' ').trim();
  return one.length > 40 ? one.slice(0, 39).trimEnd() + '…' : one;
};
export const ACCESS_WHAT: Record<Access, string> = {
  plan: 'Reads and plans. Changes nothing.',
  acceptEdits: 'Edits files. Asks before commands.',
  auto: 'Edits and runs what it judges safe.',
  fullAccess: 'Runs anything without asking.',
};

export const W = {
  commandsRunning: (n: number) => plural(n, 'command running', 'commands running'),
  app: 'Lumen',
  pinned: 'Pinned',
  /** A pull request on a row: its number and its checks. */
  prRow: (n: number, checks: string) => `#${n}${checks === 'passing' ? ' passing' : checks === 'failing' ? ' failing' : checks === 'pending' ? ' running' : ''}`,
  untitled: 'Untitled thread',
  unreadable: "Lumen couldn't read this.",
  // sidebar
  inbox: 'Inbox',
  threads: 'Threads',
  review: 'Review',
  projects: 'Projects',
  machines: 'Machines',
  usage: 'Usage',
  usageLeft: 'left this window',
  usageUnreadable: "Lumen couldn't read these limits. It asks again when you refresh.",
  working: (n: number) => `${n0(n)} working`,
  hideSidebar: 'Hide the sidebar',
  showSidebar: 'Show the sidebar',
  settings: 'Settings',
  // the first open's crumb and footer key; its other words are in words-first.ts
  gettingStarted: 'Getting started',
  kEveryShort: 'every command',
  search: 'Search and commands',
  addProject: 'Add a project',
  addProjectTitle: 'Add a project folder',
  addProjectHint: 'The folder on this computer, as a full path.',
  add: 'Add',
  projectAdded: (name: string) => `Added ${name}.`,
  projectExists: 'That folder is already a project.',
  rename: 'Rename',
  renameProject: 'Rename the project',
  removeProject: 'Remove from the list',
  projectRemoved: (name: string) => `Removed ${name} from the list. Its files are untouched.`,
  online: 'Online',
  offline: 'Offline',
  thisComputer: 'This computer',
  // list
  needsYou: 'Needs you',
  changed: 'Changed',
  done: 'Done',
  all: 'All',
  ready: 'Ready',
  doneToday: 'Done today',
  filter: 'Filter',
  showIn: 'Show threads in',
  on: 'On',
  everything: 'Every project',
  newThread: 'New thread',
  newThreadIn: (project: string) => `New thread in ${project}`,
  nothingNeedsYou: 'Nothing needs you right now.',
  emptyChanged: ['Nothing changed', 'Replies and failures show here.'],
  emptyDone: ['Nothing done yet', 'Mark a thread done to move it here.'],
  emptyThreads: ['No threads here', 'Start one with New thread.'],
  emptyThreadsFiltered: ['No threads here', 'Nothing has run here yet.'],
  emptyHere: 'Nothing is in this list.',
  goNeeds: (n: number) => (n === 1 ? '1 thread needs you' : `${n0(n)} threads need you`),
  emptyReview: ['Nothing to review', 'Replies with changes to look at show here.'],
  noProjects: 'No projects yet.',
  // the lists' polish (POLISH.md 17, 19; lane A). The words shown only in some state are in words-lists.ts.
  waitingFor: (a: string) => (a === 'now' ? 'waiting' : `waiting ${a}`),
  nThreads: (n: number) => plural(n, 'thread', 'threads'),
  zeroTitle: 'Inbox zero',
  zeroText: 'Nothing needs you, and you have seen every change.',
  stillWorking: (n: number) => (n === 1 ? '1 thread is still working.' : `${n0(n)} threads are still working.`),
  seeAll: 'See all threads',
  pick: 'Pick something from the list.',
  zeroDetailTitle: 'Nothing needs you',
  zeroDetailText: (done: number) =>
    (done ? `${plural(done, 'item', 'items')} done. ` : 'Nothing has come in yet. ') + 'When an agent asks for something, replies or fails, it shows in the inbox.',
  stillWorkingHead: 'Still working',
  noneWorking: 'No agent is working right now.',
  // keys footer
  kMove: 'move',
  kAllow: 'allow',
  kDeny: 'deny',
  kChoose: 'choose',
  kAnswer: 'answer',
  kRetry: 'retry',
  kDone: 'done',
  kOpen: 'open',
  kClose: 'close',
  // detail
  openThread: 'Open thread',
  more: 'More',
  markDone: 'Mark done',
  markUnread: 'Mark unread',
  snooze: 'Snooze until 18:00',
  snoozeTomorrow: 'Snooze until tomorrow, 09:00',
  wake: 'Wake it now',
  delete: 'Delete thread',
  deleteAsk: 'Delete this thread?',
  deleteText: "This deletes its messages. The project's files stay as they are.",
  cancel: 'Cancel',
  deleted: 'Thread deleted.',
  renameThread: 'Rename the thread',
  backTo: (what: string) => `Back to the ${what}`,
  asked: (age: string) => `asked ${age} ago`,
  failed: (age: string) => `failed ${age} ago`,
  sameNetwork: 'this computer',
  posOf: (k: number, n: number) => `${n0(k)} of ${n0(n)} in Needs you`,
  // request
  // An add-on's command (ADDONS.md §1.4) is never said to be the agent's: the engine's own words name the add-on.
  wantsTitle: (agent: string, tool: RequestTool, title?: string, addon?: string) =>
    (addon ? (title || `The add-on ${addon} wants to run a command`) : undefined) ??
    ({
      run: `${agent} wants to run a command`,
      edit: `${agent} wants to edit a file`,
      write: `${agent} wants to write a file`,
      read: `${agent} wants to read a file`,
      fetch: `${agent} wants to fetch a page`,
      other: `${agent} wants to use ${title || 'a tool'}`,
      plan: `${agent} has a plan`,
      reach: `${agent} wants to reach another computer`,
      computer: `${agent} wants to use ${title?.replace(/^Use /, '') || 'an app'}`,
    })[tool] ?? `${agent} wants to go ahead`,
  runsIn: 'Runs in',
  path: 'File',
  address: 'Address',
  tool: 'Tool',
  asksBecause: 'Asks because',
  because: (access: string, tool: RequestTool) =>
    `The thread is at ${access}, which asks before ${tool === 'run' ? 'any command' : tool === 'fetch' ? 'reaching the network' : tool === 'read' ? 'reading outside the project' : 'this'}.`,
  scope: {
    once: ['This time', 'Ask again next time'],
    thread: ['In this thread', 'This command, from now on'],
    project: (p?: string) => [p ? `Always in ${p}` : 'Always in this project', 'Any thread in this project'],
  },
  allowFor: 'Allow for',
  allowKey: (s: Scope) => ({ once: 'Allow once', thread: 'Allow in thread', project: 'Always allow', computer: 'Always allow', read: 'Allow, read only' })[s],
  deny: 'Deny',
  moveToAuto: 'Move the thread to Auto',
  movedTo: (a: string) => `Moved the thread to ${a}.`,
  didBefore: (agent: string) => `What ${agent} did before asking`,
  askedToRun: 'Asked to run this command',
  askedTo: (tool: RequestTool) => ({ run: 'Asked to run this command', edit: 'Asked to edit this file', write: 'Asked to write this file', read: 'Asked to read this file', fetch: 'Asked to fetch this page', other: 'Asked to use this tool', plan: 'Asked to build this plan', reach: 'Asked to reach another computer', computer: 'Asked to use this app' })[tool],
  copy: 'Copy',
  copyCommand: 'Copy the command',
  copied: 'Copied.',
  // question
  hasQuestion: (agent: string) => `${agent} has a question`,
  yourAnswer: 'Your answer',
  sendAnswer: 'Send answer',
  answerInWords: 'Answer in words',
  pickFirst: 'Pick an answer first.',
  answerWhy: 'Pick an answer first, or answer in words.',
  // failure
  failTitle: (hasCommand: boolean) => (hasCommand ? 'A command failed' : 'The run failed'),
  exit: (code: number) => `exit ${code}`,
  retry: 'Retry',
  whatRan: 'What ran',
  // after
  allowed: (s: Scope, p?: string) => ({ once: 'Allowed once.', thread: 'Allowed in this thread.', project: p ? `Allowed in ${p}.` : 'Allowed in this project.', computer: 'Allowed always for that computer.', read: 'Allowed to read only.' })[s],
  denied: 'Denied.',
  answered: (choice: string) => `Answered "${choice}".`,
  retrying: 'Retrying.',
  carriesOn: (agent: string) => `${agent} carries on.`,
  toldNo: (agent: string) => `Lumen told ${agent} not to.`,
  next: (agent: string, kind: string, mac: boolean) => `Next: ${agent}'s ${kind}.${mac ? ' Press ↓.' : ''}`,
  nothingElse: 'Nothing else needs you.',
  answerSent: (agent: string) => `Answer sent to ${agent}.`,
  // thread
  workingWord: 'working',
  workedFor: (d: string) => `Worked for ${d}`,
  workingNow: 'Working',
  stopped: 'Stopped',
  plan: 'Plan',
  planOf: (done: number, n: number) => `${n0(done)} of ${n0(n)}`,
  queued: (agent: string) => `Queued. ${agent} reads it after this step.`,
  remove: 'Remove',
  notice: (n: NoticeKind, x: { agent?: string; access?: string; detail?: string; applies?: AccessApplies }) =>
    ({
      stopped: `You stopped ${x.agent ?? 'the agent'}.`,
      'access-changed': accessChanged(x.access ?? 'a new access level', x.agent ?? 'The agent', x.applies),
      'access-held': x.detail
        ? `Lumen stopped ${x.agent ?? 'the agent'} at "${quoteShort(x.detail)}". ${firstLetterUpper(x.access ?? 'this level')} doesn't allow it.`
        : `Lumen stopped ${x.agent ?? 'the agent'}. It began something ${x.access ?? 'this level'} doesn't allow.`,
      'agent-changed': `Switched to ${x.agent ?? 'another agent'}.`,
      retried: 'Ran the last message again.',
      'engine-restarted': WUN.restarted(x.detail, x.agent ?? 'the agent'),
      'turn-undone': WUN.undoneNote(),
      restored: 'The files went back to how they were before this message. The conversation stays as it was.',
      'restore-undone': 'The files are back as they were before the undo.',
      'worktree-made': x.detail ? `This thread now works in a worktree of its own, on ${x.detail}.` : 'This thread now works in a worktree of its own.',
      merged: "Merged into the project's folder and staged. Nothing was committed.",
      discarded: 'The worktree and its branch were discarded.',
      committed: x.detail ? `Committed ${x.detail}.` : 'Committed.',
      pushed: x.detail ? `Pushed ${x.detail}.` : 'Pushed the branch.',
      'pr-opened': x.detail ? `Opened pull request #${x.detail}.` : 'Opened a pull request.',
      // BOTS.md: drawn by bots/BotNoteLine.svelte from what they carry.
      'bot-note': '',
      // ADDONS.md: what an add-on posted, marked as the add-on's (never hers or an agent's).
      'addon-note': x.detail ?? 'An add-on wrote here.',
      'bot-watch': '',
      reverted: x.detail ? `You reverted a change to ${x.detail.slice(x.detail.lastIndexOf('/') + 1)}. A copy was kept first.` : 'You reverted a change. A copy was kept first.',
      // PROTOCOL-2.md "Spend and budgets": the engine's own words say which budget and how to raise it.
      'budget-stopped': x.detail ?? '',
      // GITHUB.md: a watched pull request's change in its own words ("#12: checks failed (build)"), a merge, a switch.
      'pr-watch': x.detail ? `Pull request ${x.detail}.` : 'The watched pull request changed.',
      'pr-merged': x.detail ? `Merged pull request #${x.detail}.` : 'Merged the pull request.',
      switched: x.detail ? `Switched to ${x.detail}.` : 'Switched branch.',
      // PROJECTS.md: a worktree's setup script.
      'setup-ran': "The worktree's setup ran.",
      'setup-failed': `The worktree's setup ${x.detail && /^-?\d+$/.test(x.detail) ? `failed with exit code ${x.detail}` : x.detail === 'stopped' ? 'was stopped' : `didn't run: ${x.detail}`}.`,
      'setup-held': "At Plan, the worktree's setup didn't run.",
      // r12-activity: drawn from what they carry by screens/thread/NoticeLine.svelte; these words where it can't.
      'model-changed': 'The model changed.',
      'effort-changed': 'The effort changed.',
      // IMPORT.md: an imported thread's first entry; detail the app's id.
      // r17-terms: drawn by terms/CommentLine.svelte from what it carries.
      comment: '',
      // R25-WAKE.md: drawn by wake/HelpersToldLine.svelte from its helpers; its plain sentence where it can't.
      context: x.detail ?? '',
      'agent-question': x.detail ?? '',
      'helpers-told': x.detail ?? '',
      imported: `Imported from ${({ lumen: 'old Lumen', t3code: 'T3 Code', claude: 'Claude Code', codex: 'Codex', opencode: 'OpenCode', pi: 'Pi' } as Record<string, string>)[x.detail ?? ''] ?? 'another app'}. What came before is as it was there.`,
    })[n] ?? '',
  askCard: (agent: string, tool: RequestTool) => ({ run: `${agent} wants to run`, edit: `${agent} wants to edit`, write: `${agent} wants to write`, read: `${agent} wants to read`, fetch: `${agent} wants to fetch`, other: `${agent} wants to use`, plan: `${agent} has a plan:`, reach: `${agent} wants to reach`, computer: `${agent} wants to use` })[tool],
  readyCard: (files: number) => `Ready for review: ${plural(files, 'file', 'files')}`,
  reviewChanges: 'Review the changes',
  failedCard: 'It failed',
  // composer
  message: (agent: string) => `Message ${agent}`,
  messageWorking: (agent: string) => `Message ${agent}. It reads it after this step.`,
  answerWords: (agent: string) => `Answer ${agent} in words`,
  whatShouldItDo: 'What should it do?',
  send: 'Send',
  stop: 'Stop',
  stopAgent: (agent: string) => `Stop ${agent}`,
  stoppedAgent: (agent: string) => `Stopped ${agent}.`,
  attach: 'Attach',
  attachLater: "This computer's engine can't take files or saved prompts.",
  agentWhileWorking: 'The agent can change once it stops.',
  agentDefault: "The agent's own default",
  model: 'Model',
  accessLevel: 'Access',
  agent: 'Agent',
  sendNow: (agent: string) => `Sent to ${agent}.`,
  queuedToast: (agent: string) => `Queued for ${agent}.`,
  // new thread
  startThread: 'Start a thread',
  project: 'Project',
  noProject: 'No project',
  notInstalled: 'Not installed',
  demoHint: 'The demo agent acts out a word in your message: request, question, fail, change, plan, command, steps, sub-agent, long, slow or usage. Anything else, it echoes.',
  // r11-more: 'not-here' is set only for Muse on Windows (the engine runs it on a Mac and Linux).
  agentProblem: (p: string) => ({ 'not-signed-in': 'Not signed in', 'too-old': 'Too old', 'failed-to-start': "Didn't start", 'not-here': 'Not on Windows' })[p] ?? 'Unavailable',
  started: 'Thread started.',
  needsText: 'Write what it should do first.',
  // review
  summary: 'Summary',
  changes: 'Changes',
  thread: 'Thread',
  files: 'Files',
  readyToReview: 'Ready to review',
  // base is "" in a repository with no commit yet: every file is new and there is nothing to name.
  againstBase: (n: number, base: string) => (base ? `${plural(n, 'file', 'files')} against ${base}` : `${plural(n, 'file', 'files')}, no commit yet`),
  viewedOf: (v: number, n: number) => `${n0(v)} of ${n0(n)} viewed`,
  viewed: 'Viewed',
  showAll: (n: number) => `Show all ${n0(n)} files`,
  bigFile: (n: number) => `${plural(n, 'changed line', 'changed lines')}.`,
  loadDiff: 'Load the diff',
  showMore: (n: number) => `Show ${n0(n)} more lines`,
  left: (n: number) => `${n0(n)} left`,
  binary: 'A binary file. Its lines are not shown.',
  noLines: 'No lines changed.',
  renamedFrom: (p: string) => `Renamed from ${p}`,
  commentLine: 'Comment on this line',
  comment: 'Comment',
  edit: 'Edit',
  pendingComment: 'Pending. It goes when you send the review.',
  commentAdded: (agent: string) => `Comment added. It goes to ${agent} when you send the review.`,
  sendReview: (agent: string) => `Send to ${agent}`,
  sendReviewWhy: 'Add a comment first.',
  reviewSent: (agent: string) => `Sent to ${agent}.`,
  truncated: 'More files changed than Lumen lists.',
  fold: (p: string) => `Fold ${p}`,
  unfold: (p: string) => `Open ${p}`,
  // command menu
  cmdPlaceholder: "Type a command or a thread's name",
  cmdLabel: 'Commands',
  thisItem: 'This item',
  goTo: 'Go to',
  nothingMatches: 'Nothing matches.',
  answerWith: (t: string) => `Answer: ${t}`,
  // toasts
  undo: 'Undo',
  markedDone: 'Marked done.',
  snoozedUntil: (t: string) => `Snoozed until ${t}.`,
  woke: 'Woken.',
  markedUnread: 'Marked unread.',
  // the entry points to Devices on a computer; everything else for the phone, the Fold and Devices is in
  // words-phone.ts, loaded with them
  devices: 'Devices',
  pairPhone: 'Pair a phone',
  // errors
  failedAction: 'That did not go through.',
  missingAttachment: 'An attachment is unavailable. Remove it or attach it again, then retry.',
  engineGone: 'Lumen lost its connection to the engine. It tries again by itself.',
  conflict: 'That changed while you looked. Lumen shows it as it is now.',
  unavailable: 'That agent is not available on this computer.',
};

/** What an attention kind is called in "Next: Codex's request". */
export const kindWord = (k: AttentionKind) => (k === 'question' ? 'question' : k === 'request' ? 'request' : k);

/** The subline of a row, from the shell's facts. */
/** The tinted label that leads a row's second line, and wherever a state is named (polish 1, noted 2026-11-24). The
 *  same words on every device. Its colour comes from its tone: amber, blue, green, red or grey. */
export type LabelKind = 'request' | 'question' | 'review' | 'failure' | 'running' | 'working' | 'finished' | 'stopped' | 'waiting' | 'done';
export type LabelTone = 'work' | 'amber' | 'blue' | 'green' | 'red' | 'grey';
export const STATE_WORDS: Record<LabelKind, string> = {
  request: 'Asks to run',
  question: 'Asks you',
  review: 'Ready for review',
  failure: 'Failed',
  running: 'Running',
  working: 'Working',
  // Round 28 (Sam's 123): the agent ended its turn. "Replied", so it is never taken for Done (she put it away).
  finished: 'Replied',
  stopped: 'Stopped',
  waiting: 'Waits for you',
  done: 'Done',
};
export const STATE_TONE: Record<LabelKind, LabelTone> = { request: 'amber', question: 'blue', review: 'green', failure: 'red', running: 'work', working: 'work', finished: 'grey', stopped: 'grey', waiting: 'amber', done: 'grey' };
/** A request's label by what it asks to do: a command is "Asks to run"; the others say their own verb. */
const ASKS: Record<RequestTool, string> = { run: 'Asks to run', edit: 'Asks to edit', write: 'Asks to write', read: 'Asks to read', fetch: 'Asks to fetch', other: 'Asks to use', plan: 'Has a plan', reach: 'Asks to reach', computer: 'Asks to use' };
export interface RowLabel {
  kind: LabelKind;
  tone: LabelTone;
  word: string;
  /** What follows the label on the line: a command, a question, "14 files", an error, a time, a summary. */
  rest: string;
  /** rest is a command, shown in JetBrains Mono. */
  mono: boolean;
  /** r23-inbox: after the rest, in plain type: how long a working row's step has run ("3m 12s"). */
  after?: string;
}
/** A row's label and the rest of its line, from the same fields subline() reads. None for a thread with nothing to say. */
export function rowLabel(kind: AttentionKind, x: { detail?: string; tool?: RequestTool; files?: number; elapsed?: string; run?: string; done?: boolean; addon?: string; step?: StepKind; helpers?: number }): RowLabel | null {
  const d = x.detail?.trim() ?? '';
  // The rest never repeats the label: an answer that starts "Finished." or an error "Failed: …" loses those words.
  const make = (k: LabelKind, rest: string, mono = false, word = STATE_WORDS[k]): RowLabel => ({ kind: k, tone: STATE_TONE[k], word, rest: mono ? rest : rest.replace(new RegExp(`^${word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}[.:]\\s*`, 'i'), ''), mono });
  // A thread the person marked done reads as done, whatever it last asked: what it asked is no longer theirs to answer.
  // Its last answer or its change's size stays as the rest; a request's command, a question or an error does not.
  if (x.done && x.run !== 'working') return make('done', kind === 'finished' || kind === 'none' ? d : kind === 'review' && x.files ? plural(x.files, 'file', 'files') : '');
  switch (kind) {
    case 'request':
      // An add-on's request names the add-on, never the agent (ADDONS.md §1.4): "Run tests asks to run npm test".
      return x.tool && d ? make('request', d, x.tool === 'run', x.addon?.trim() ? `${x.addon.trim()} ${ASKS[x.tool].toLowerCase()}` : ASKS[x.tool]) : make('waiting', '');
    case 'question':
      return make('question', d);
    case 'review':
      return make('review', x.files ? plural(x.files, 'file', 'files') : '');
    case 'failure':
      return make('failure', d);
    case 'working':
      // R25-WAKE.md: its turn ended and helpers it started still work (the engine says so: working, its run idle).
      if (x.run === 'idle') return make('working', x.elapsed ?? '', false, WWK.waiting(x.helpers ?? 0));
      // r23-inbox (Sam's 10): with the step's kind, what the agent does in words and how long it has run.
      if (d && x.step) {
        const w = stepNow(x.step, d);
        return { ...make('running', w.rest, w.mono, w.word), ...(x.elapsed ? { after: x.elapsed } : {}) };
      }
      return d ? { ...make('running', d, true), ...(x.elapsed ? { after: x.elapsed } : {}) } : make('working', x.elapsed ?? '');
    case 'finished':
      return make('finished', d);
    case 'stopped':
      return make('stopped', '');
    default:
      return x.run === 'working' ? make('working', x.elapsed ?? '') : x.run === 'failed' ? make('failure', d) : d ? make('finished', d) : null;
  }
}
/** The usage meter's colour (polish 5): green at 50% left or more, amber from 20%, red under 20%. */
export const meterTone = (left: number): 'ok' | 'mid' | 'low' => (left >= 50 ? 'ok' : left >= 20 ? 'mid' : 'low');
/** A change's size as five squares (polish 1): how many are green, the rest red, in the change's proportion. A change
 *  with lines gets at least one square of each kind it has. */
export function diffSquares(add: number, del: number): number {
  const all = add + del;
  if (all <= 0) return 0;
  let g = Math.round((5 * add) / all);
  if (add > 0 && g === 0) g = 1;
  if (del > 0 && g === 5) g = 4;
  return g;
}
/** The bot label after a bot's name (way A). */
export const BOT_WORD = 'bot';

export function subline(kind: AttentionKind, agent: string, x: { detail?: string; tool?: RequestTool; files?: number; exit?: number; elapsed?: string; run?: string; addon?: string }): string {
  const d = x.detail?.trim();
  switch (kind) {
    case 'request':
      if (x.addon?.trim()) agent = x.addon.trim();
      // The engine says what kind of thing is asked (attention.tool); without it the row does not guess.
      if (!d || !x.tool) return `${agent} is waiting for you`;
      return `${W.askCard(agent, x.tool)} ${d}`;
    case 'question':
      return d ? `${agent} asks: ${d}` : `${agent} has a question`;
    case 'failure':
      return d ? `Failed: ${d}` : 'Failed.';
    case 'review':
      return x.files ? `${agent} is ready for review: ${plural(x.files, 'file', 'files')}` : `${agent} is ready for review`;
    case 'working':
      return d ? `${agent} is running ${d}${x.elapsed ? `, ${x.elapsed} in` : ''}` : `${agent} is working${x.elapsed ? `, ${x.elapsed} in` : ''}`;
    case 'finished':
      return d || 'Replied.';
    case 'stopped':
      return `${agent} was stopped`;
    default:
      return x.run === 'working' ? `${agent} is working` : x.run === 'failed' ? 'Failed.' : d || 'Replied.';
  }
}
export function stepWords(s: Step): { verb: string; obj?: string; mono: boolean } {
  // A step cut short by Stop or by an engine restart: "Stopped while running npm test".
  if (s.state === 'stopped') {
    const w = stepWords({ ...s, state: 'running' });
    return { ...w, verb: `Stopped while ${w.verb.toLowerCase()}` };
  }
  switch (s.kind) {
    case 'read':
      return { verb: s.state === 'running' ? 'Reading' : 'Read', obj: s.path, mono: true };
    case 'edit':
      return { verb: s.state === 'running' ? 'Editing' : 'Edited', obj: s.path, mono: true };
    case 'write':
      return { verb: s.state === 'running' ? 'Writing' : 'Wrote', obj: s.path, mono: true };
    case 'run':
      return { verb: s.state === 'denied' ? 'Not run:' : s.state === 'running' ? 'Running' : 'Ran', obj: s.command, mono: true };
    case 'search':
      return { verb: s.state === 'running' ? 'Searching' : 'Searched', obj: s.detail, mono: false };
    case 'fetch':
      return { verb: s.state === 'running' ? 'Fetching' : 'Fetched', obj: s.detail ?? s.path, mono: true };
    case 'think':
      return { verb: s.state === 'running' ? 'Thinking' : 'Thought it through', mono: false };
    case 'tool':
      return toolStep(s.title, s.state === 'running');
    case 'agent':
      return { verb: s.state === 'running' ? 'Running a sub-agent,' : 'Ran a sub-agent,', obj: s.title, mono: false };
    default:
      return { verb: 'Did something', mono: false };
  }
}

/** "read 9 files, edited 3" from an entry's steps. */
export function stepCounts(steps: Step[]): string {
  const read = new Set(steps.filter((s) => s.kind === 'read').map((s) => s.path)).size;
  const edited = new Set(steps.filter((s) => s.kind === 'edit' || s.kind === 'write').map((s) => s.path)).size;
  const ran = steps.filter((s) => s.kind === 'run' && s.state !== 'denied').length;
  const parts: string[] = [];
  if (read) parts.push(`read ${plural(read, 'file', 'files')}`);
  if (edited) parts.push(read ? `edited ${n0(edited)}` : `edited ${plural(edited, 'file', 'files')}`);
  if (ran) parts.push(`ran ${plural(ran, 'command', 'commands')}`);
  return parts.join(', ');
}

export const firstLetterUpper = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

// ---------- the shell's feel (polish lane B, R4-SHELL.md) ----------
/** When a usage window's limit resets (polish 43): "resets in 2h 10m", "resets in 40m", "resets on Monday" beyond a
 *  day, "resets on Dec 3" beyond six. Nothing when the time is unknown or past. Worked out when drawn, never ticked. */
export function resetsIn(at: number | undefined, now = Date.now()): string | null {
  if (!at || at <= now) return null;
  const min = Math.ceil((at - now) / 60_000);
  if (min < 1) return 'resets in under a minute';
  if (min < 60) return `resets in ${min}m`;
  if (min < 24 * 60) return `resets in ${Math.floor(min / 60)}h ${String(min % 60).padStart(2, '0')}m`;
  const d = new Date(at);
  return min < 6 * 24 * 60 ? `resets on ${d.toLocaleDateString(undefined, { weekday: 'long' })}` : `resets on ${d.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })}`;
}
export const WB = {
  newThreadKey: 'New thread',
  /** A machine's agents at work, for its tooltip and a screen reader: "Claude Code and Lumi working". */
  workingOn: (names: string[]) => `${names.length > 1 ? names.slice(0, -1).join(', ') + ' and ' + names[names.length - 1] : names[0]} working`,
};

// ---------- requests, failures, reviews and the command menu (polish lane D, R4-REQUESTS.md) ----------
/** The icon a main key carries before its word (polish 47, 15 px): another lane gives a key its icon with
 *  `<Icon name={KEY_ICON.send} size={15} />` as the key's first child; `.btn` spaces and colours it. */
// Round 14, lane solar (Sam's pick E): Allow and Deny with Solar's check-circle and close-circle everywhere they show.
export const KEY_ICON = { allow: 'circle-check', deny: 'circle-x', open: 'arrow-up-right', send: 'send', review: 'git-pull-request', retry: 'refresh-cw' } as const;
/** How far each of a request's answers reaches (polish 29): one bar for this time, two for the thread, three for the
 *  project. */
export const SCOPE_REACH: Record<Scope, 1 | 2 | 3> = { once: 1, thread: 2, project: 3, computer: 3, read: 1 };
/** The totals at the right of a list of steps (polish 46): "3 steps · 3.3s · +46 −9", from the parts that exist. `ms`
 *  is the top-level steps' time (a sub-agent's steps run inside its own), absent when none was timed. */
export function stepTotals(steps: readonly Step[]): { count: string; ms?: number; add: number; del: number } | null {
  if (!steps.length) return null;
  let ms: number | undefined, add = 0, del = 0;
  for (const s of steps) {
    if (s.ms !== undefined && !s.parent) ms = (ms ?? 0) + s.ms;
    add += s.add ?? 0;
    del += s.del ?? 0;
  }
  return { count: plural(steps.length, 'step', 'steps'), ms, add, del };
}
export const WR = {
  /** Above the agent's reason (polish 42). */
  says: (agent: string) => `${agent} says`,
  /** The queue's dots in the footer, for a screen reader (32). */
  machineOnline: 'online',
  machineOffline: 'offline',
};
// ---------- end of lane D ----------

// A tool an agent or a bot called through MCP comes as `mcp__<server>__<tool>` (round 7: a bot's step read "Used
// mcp__lumen__list_threads"). Lumen's own tools (the engine's bots/tools.rs) say what they did; another server's
// tool is named in words, with its server.
const LUMEN_TOOLS: Record<string, [string, string]> = {
  list_threads: ['Looking at your threads', 'Looked at your threads'],
  read_thread: ['Reading a thread', 'Read a thread'],
  list_inbox: ['Looking at your inbox', 'Looked at your inbox'],
  ask_thread: ['Asking a thread', 'Asked a thread'],
  spawn_agent: ['Starting an agent', 'Started an agent'],
  answer_inbox: ['Answering in your inbox', 'Answered in your inbox'],
  ask_bot: ['Asking another bot', 'Asked another bot'],
};
export function toolStep(title: string | undefined, running: boolean): { verb: string; obj?: string; mono: boolean } {
  const m = /^mcp__([^_]+(?:_[^_]+)*?)__(.+)$/.exec(title ?? '');
  if (!m) return { verb: running ? 'Using' : 'Used', obj: title, mono: false };
  const [, server, tool] = m;
  const own = server === 'lumen' ? LUMEN_TOOLS[tool] : undefined;
  if (own) return { verb: own[running ? 0 : 1], mono: false };
  return { verb: running ? 'Using' : 'Used', obj: `${tool.replace(/_/g, ' ')} from ${server.replace(/_/g, ' ')}`, mono: false };
}
