// Every sentence of Lumi and bots (docs/BOTS.md). Plain words, whole sentences (UI-RULES.md section 12).
import type { Access, BotNoteKind, BotRefusal, ToolRefusal, UsageWindowName, WatchScope } from '../protocol/types';

const n0 = (n: number) => new Intl.NumberFormat().format(n);
const LEVEL: Record<Access, string> = { plan: 'Plan', acceptEdits: 'Auto-edit', auto: 'Auto', fullAccess: 'Full access' };
const WINDOW: Record<UsageWindowName, string> = { '5h': 'five hours', week: 'week', month: 'month' };

export const WBT = {
  bots: 'Bots',
  newBot: 'New bot',
  pauseAll: 'Pause all bots',
  paused: 'All bots are paused. Nothing runs and nothing is watched until you turn this off.',
  resume: 'Resume',
  chat: 'Chat',
  activity: 'Activity',
  settings: 'Settings',
  back: 'Back',
  on: 'On',
  off: 'Off',
  offNote: (name: string) => `${name} is off. It runs nothing and watches nothing until you turn it on.`,
  turnOn: 'Turn on',
  bot: 'bot',
  runsOn: (agent: string, model?: string) => (model ? `${agent} · ${model}` : agent),
  runs: (h: number, cap: number) => `${n0(h)} of ${n0(cap)} runs this hour`,
  working: 'working',
  waitingOnYou: 'waiting for you',
  unread: 'New lines',
  empty: (name: string) => `Write to ${name}. It answers by running its agent here, and can look at your threads with Lumen's tools.`,
  emptyNone: 'No bots yet. A bot runs an agent on this computer with a standing brief, watches your threads and tells you what needs you.',
  ask: (name: string) => (name.length > 16 ? 'Write a message' : `Message ${name}`),
  askOff: (name: string) => `${name} is off`,
  whatNeedsMe: 'What needs me?',
  summarize: 'Sum up my threads',
  stop: 'Stop',
  send: 'Send',
  attach: 'Attach files',
  newConversation: 'New conversation',
  earlier: 'Earlier conversations',
  conversationFrom: (when: string) => `Conversation from ${when}`,
  backToNow: 'Back to the conversation now',
  removed: 'The bot was removed.',
  mentioned: (name: string) => `Asked ${name}. Its answer comes here and in its chat.`,
  refused: (r: BotRefusal | undefined, name: string) =>
    r === 'off'
      ? `${name} is off. Turn it on in Bots first.`
      : r === 'paused'
        ? 'All bots are paused. Resume them in Bots first.'
        : r === 'hour'
          ? `${name} has run as often as you allow this hour.`
          : r === 'day'
            ? `${name} has run as often as you allow today.`
            : r === 'busy'
              ? `${name} is working. Wait for it, or stop it.`
              : r === 'agent'
                ? `${name}'s agent cannot run on this computer now.`
                : `${name} did not start.`,
  // a line in a bot's chat, and a note in a thread
  note: (kind: BotNoteKind, o: { title?: string; agent?: string; pct?: number; window?: UsageWindowName; from?: string }) => {
    const t = o.title?.trim() || 'Untitled thread';
    switch (kind) {
      case 'needs':
        return `${t} needs you.`;
      case 'failed':
        return `${t} failed.`;
      case 'finished':
        return `${t} replied.`;
      case 'limit':
        return `${o.agent ?? 'An agent'} has used ${n0(o.pct ?? 0)}% of its ${o.window ? WINDOW[o.window] : ''} limit.`.replace('  ', ' ');
      case 'asked':
        return `${o.from ?? 'Another bot'} asked, for you:`;
      default:
        return '';
    }
  },
  openThread: 'Open the thread',
  openChat: (name: string) => `Open ${name}'s chat`,
  answeredHere: (name: string) => `${name} answered`,
  // activity
  activityHead: "Every call it made with Lumen's tools, newest first.",
  activityEmpty: (name: string) => `${name} has made no calls yet.`,
  olderCalls: 'Older calls',
  outcome: { ok: 'Done', refused: 'Refused', failed: 'Failed' } as Record<string, string>,
  kind: { chat: 'In its chat', mention: 'Mentioned in a thread', asked: 'Asked by another bot' } as Record<string, string>,
  why: {
    level: 'its level does not allow it',
    above: 'the thread runs above its level',
    'not-asked': 'you did not ask for it',
    onward: "a bot that was asked can't ask another",
    'asks-used': 'a job can ask three times at most',
    'calls-used': 'the job made 200 calls',
    busy: 'the other bot was working',
    off: 'off or paused',
    cap: 'it reached its spending guard',
    'not-found': 'no such thing',
    bad: "Lumen couldn't read the call",
    'not-started': 'it did not start that thread',
  } as Record<ToolRefusal, string>,
  tools: {
    list_threads: 'Listed your threads',
    read_thread: 'Read a thread',
    list_inbox: 'Listed what waits for you',
    ask_thread: 'Sent a thread a message',
    spawn_agent: 'Started a thread',
    answer_inbox: 'Answered a request or question',
    ask_bot: 'Asked another bot',
  } as Record<string, string>,
  // settings
  name: 'Name',
  face: 'Face',
  initials: 'Letters',
  colour: 'Colour',
  picture: 'Picture',
  pickPicture: 'Pick a picture',
  noPicture: 'Use letters',
  agent: 'Runs on',
  model: 'Model',
  agentsOwn: "The agent's own",
  // BOTS.md: an agent without `tools` in its `can` gets no Lumen tools in a bot's job.
  noTools: (agent: string, acp: boolean) =>
    acp
      ? `A bot on ${agent} has Lumen's tools only if ${agent} takes MCP servers over HTTP; otherwise it can talk with you but not look at your threads or act on them.`
      : `A bot on ${agent} has no Lumen tools. It can talk with you but can't look at your threads or act on them. ${agent} can't be given them for one run without changing its own settings, which Lumen never does.`,
  effort: 'Effort',
  brief: 'Who it is and how it talks',
  briefHint: 'In your words. Its agent is given this at the start of every conversation.',
  level: 'What it may do by itself',
  levelWhat: {
    plan: 'Reads your threads and tells you. Changes nothing.',
    acceptEdits: 'Also sends threads messages, answers their questions and denies their requests.',
    auto: 'Also starts threads, at Auto or below.',
    fullAccess: 'Also allows what threads ask to run, commands included.',
  } as Record<Access, string>,
  holdFull: 'Hold to give Full access',
  fullWarn: 'With Full access it may allow any command a thread asks to run, without you.',
  levelName: (a: Access) => LEVEL[a],
  guard: 'Spending guard',
  perHour: 'Runs an hour',
  perDay: 'Runs a day',
  guardNote: 'Each answer, mention or ask is one run. Past these it says so and runs nothing.',
  watch: 'Watching',
  scope: { none: 'Nothing', all: 'Every thread', projects: 'These projects', threads: 'These threads' } as Record<WatchScope, string>,
  needs: 'When one needs me',
  fails: 'When one fails',
  finishes: 'When one replies',
  limits: "The agents' limits",
  limitAt: (pct: number) => `Tell me at ${n0(pct)}% used`,
  watchNote: 'It tells you with a notice and a line in its chat, as Notifications allow. Watching runs nothing.',
  noProjects: 'No projects yet.',
  noThreads: 'No threads yet.',
  untitled: 'Untitled thread',
  save: 'Save',
  saved: 'Saved.',
  make: 'Make the bot',
  cancel: 'Cancel',
  remove: 'Remove this bot',
  removeAsk: (name: string) => `Remove ${name}? Its conversations, activity and memory folder go with it.`,
  removeKey: 'Remove',
  nameTaken: 'Another bot has that name.',
  newName: 'Scout',
};
