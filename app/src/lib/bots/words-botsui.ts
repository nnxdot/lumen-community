// Round 9's sentences for Bots as messaging (docs/BOTS.md, "Bots as messaging" and "How a bot answers"). Plain words,
// whole sentences (UI-RULES.md section 12). The rest of Bots' words are in words-bots.ts.
import type { BotLast, BotNote, BotSecretAsk } from '../protocol/types';

const n0 = (n: number) => new Intl.NumberFormat().format(n);
const TOOL_WAIT: Record<string, string> = {
  ask_bot: "another bot's answer",
  read_thread: 'a thread',
  list_threads: 'your threads',
  list_inbox: 'your Inbox',
  ask_thread: "a thread's agent",
  spawn_agent: 'a new thread',
  answer_inbox: 'an answer',
  request_secret: 'a secret',
};

export const WBU = {
  search: 'Search bots and what they said',
  searchOne: (name: string) => `Search ${name}'s chats and memory`,
  searchChat: 'Search this chat',
  closeSearch: 'Close the search',
  inWhatTheySaid: 'In what they said',
  inMemory: 'Memory',
  noHits: (q: string) => `Nothing found for "${q}".`,
  searching: 'Searching…',
  footer: 'Bots watch your threads and tell you what needs you.',
  noMessages: 'No messages yet',
  you: 'You',
  youSaid: (t: string) => `You: ${t}`,
  working: 'Working',
  waiting: 'Waiting for you',
  asksSecret: (name: string) => `Asks you for ${name}`,
  stuck: (min: number) => `No progress for ${n0(min)} min`,
  off: 'Off',
  on: 'On',
  where: (machine?: string) => (machine ? `on ${machine}` : ''),
  unreadN: (n: number) => (n === 1 ? '1 new message' : `${n0(n)} new messages`),
  moreAbout: (name: string) => `${name}: activity and settings`,
  more: 'More',
  today: 'Today',
  yesterday: 'Yesterday',
  sent: 'Sent',
  workingDots: (name: string) => `${name} is working`,
  workedFor: (t: string) => `Worked for ${t}`,
  workingNow: 'Working now',
  stopped: 'Stopped.',
  failed: 'It failed.',
  sources: 'Sources',
  aboutThread: 'Asked from a thread',
  askedBy: (name: string) => `${name} asked, for you`,
  pictures: 'Pictures',
  openPicture: (name: string) => `Open ${name}`,
  openThread: (title: string) => `Open ${title}`,
  threadGone: 'This thread is gone.',
  // a thread card's state, in words
  state: {
    request: 'asks to run a command',
    question: 'has a question',
    failure: 'failed',
    review: 'ready for review',
    working: 'working',
    finished: 'replied',
    done: 'done',
    idle: 'idle',
  } as Record<string, string>,
  // lines in a bot's chat (round 9)
  line: (n: BotNote, agent?: string): string => {
    switch (n.kind) {
      case 'working':
        return "Working on it. I'll tell you when it's done.";
      case 'stuck': {
        const t = n.text ?? '';
        const tool = t.startsWith('mcp__lumen__') ? TOOL_WAIT[t.slice(12)] : undefined;
        const what = tool ? `waiting on ${tool}` : t ? `on ${t}` : '';
        return `No progress for ${n0(n.minutes ?? 0)} min${what ? ` ${what}` : ''}.`;
      }
      case 'stopped':
        return `Stopped after ${n0(n.minutes ?? 0)} min with no progress.`;
      case 'secret':
        return n.text ? `${n.title ?? 'The secret'} is saved where only the bot reads it.` : `You did not give ${n.title ?? 'the secret'}.`;
      case 'limit':
        return `${agent ?? 'An agent'} has used ${n0(n.pct ?? 0)}% of its ${n.window === 'week' ? 'weekly' : n.window === 'month' ? 'monthly' : '5-hour'} limit`;
      default:
        return '';
    }
  },
  stuckCommand: (t: string) => t,
  // the conversation's menu
  newConversation: 'New conversation',
  earlier: 'Earlier conversations',
  conversationN: (i: number) => `Conversation ${n0(i)}`,
  turnOff: 'Turn off',
  turnOn: 'Turn on',
  activity: 'Activity',
  settings: 'Settings',
  chat: 'Chat',
  // the message box
  message: (name: string) => (name.length > 16 ? 'Write a message' : `Message ${name}`),
  attach: 'Attach files',
  send: 'Send',
  stop: 'Stop',
  // a secret asked for
  secretAsk: (name: string, s: BotSecretAsk) => `${name} asks for ${s.name}`,
  secretNote: 'Entered here, it is saved on this computer in a file only the bot reads. It never shows in the chat.',
  secretField: (s: BotSecretAsk) => `The value of ${s.name}`,
  secretSave: 'Save it',
  secretNo: 'Not now',
  secretSaved: 'Saved privately.',
  // How it answers (settings)
  talkHead: 'How it answers',
  quick: 'Answer at once',
  quickNote: "A question that needs no work is answered in a moment on its agent's lightest model, with none of Lumen's tools. It hands over to a full job when it needs the computer.",
  pickModel: 'Pick the model for each job',
  pickModelNote: "Chatter goes to its agent's lightest model, research and long talks to its most capable, the rest to the model above.",
  sayWorking: "Say when it's working on something",
  sayWorkingNote: 'After 10 seconds with nothing said, it says that it is working on it.',
  stuckAfter: "Say it's stuck after",
  minutes: 'minutes',
  stuckNote: (m: number) => `A job with no progress for ${n0(m)} minutes says so, and Lumen stops it at ${n0(m * 3)} minutes.`,
  stuckBad: 'Between 1 and 60 minutes.',
  last: (l: BotLast | undefined) => (l ? (l.by === 'you' ? `You: ${l.text}` : l.text) : ''),
};
