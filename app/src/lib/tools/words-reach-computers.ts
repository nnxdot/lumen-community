// r22-reach (docs/REACH.md): the words of a thread that reaches her other computers: the request (R1), the started
// agent's card (C), and the settings (S). Plain and short, in the app's own voice.
import type { Access, BotReach, ReachAction, ReachMode, RemoteRun } from '../protocol/types';

const LEVEL: Record<Access, string> = { plan: 'Plan', acceptEdits: 'Auto-edit', auto: 'Auto', fullAccess: 'Full access' };

export const WRC = {
  // The request
  wants: (agent: string, action: ReachAction): [string, string, string] =>
    action === 'start'
      ? [`${agent} wants to `, 'start an agent', ' on ']
      : action === 'send'
        ? [`${agent} wants to `, 'send to a thread', ' on ']
        : [`${agent} wants to `, 'read the threads', ' on '],
  computer: 'Computer',
  agent: 'Agent',
  project: 'Project',
  level: 'Level',
  thread: 'Thread',
  told: 'It will be told',
  sent: 'It will be sent',
  online: 'online',
  offline: 'offline',
  via: (v?: string) => (v === 'relay' ? 'through the relay' : v === 'direct' ? 'same network' : ''),
  ownFolder: 'A folder of its own',
  levelOf: (a: Access) => LEVEL[a],
  levelNote: "this thread's level or below",
  fullNote: 'everything, without asking there',
  // The arrow's menu
  scope: {
    once: (agent: string, computer: string, action: ReachAction): [string, string] => [
      'Allow once',
      action === 'start' ? `Only this start of ${agent} on ${computer}` : action === 'send' ? `Only this message to ${computer}` : `Only this look at ${computer}`,
    ],
    thread: (computer: string): [string, string] => ['For this thread', `Its agent may read, send and start agents on ${computer} until the thread ends`],
    computer: (computer: string): [string, string] => [`Always for ${computer}`, 'Every thread, at its own level. Change it in Settings, Tools'],
    read: (): [string, string] => ['Allow, but read only', 'Its threads, never start or send'],
  },
  allowKey: (s: string, computer: string) =>
    s === 'thread' ? 'For this thread' : s === 'computer' ? `Always for ${computer}` : s === 'read' ? 'Read only' : 'Allow once',
  // The card
  run: {
    starting: 'Starting',
    working: 'Working',
    asks: 'Asks to run a command',
    finished: 'Replied',
    failed: 'Failed',
    stopped: 'Stopped',
    offline: 'Offline',
  } satisfies Record<RemoteRun, string>,
  asksQuestion: 'Asks you something',
  open: 'Open',
  openName: (t: string) => `Open ${t}`,
  answerHere: 'answer it there or here',
  wantsRun: (what: string) => `Wants to run ${what}`,
  wantsOther: (what: string) => `Wants ${what}`,
  kept: (computer: string) => `Its work is kept there; it shows again when ${computer} is back`,
  since: (t: string) => `since ${t}`,
  allow: 'Allow',
  deny: 'Deny',
  startedOn: (n: number) => (n === 1 ? 'An agent on another computer' : `${n} agents on other computers`),
  // Settings → Tools
  reachRow: 'Reach your other computers',
  reachHelp: "A thread's agent may read the threads on your other computers, send to them and start agents there, at its own level or below.",
  reachHelpCloud: 'This is a cloud computer of yours, so its threads reach all your computers unless you limit it here.',
  mode: {
    off: ['Off', 'Its tools see this computer alone'],
    ask: ['Asks first', 'A request in the thread each time, unless allowed for the thread or the computer'],
    allowed: ['Allowed', 'No request; every agent it starts shows in the thread as a card'],
  } satisfies Record<ReachMode, [string, string]>,
  whichRow: 'Which computers',
  allN: (n: number) => (n === 1 ? 'The one' : `All ${n}`),
  someN: (n: number, of: number) => `${n} of ${of}`,
  none: 'No other computers yet',
  always: (names: string) => `Allowed "Always" so far: ${names}`,
  alwaysHead: 'Allowed "Always" so far:',
  alwaysNone: 'None allowed "Always" yet',
  forgetAlways: (name: string) => `Stop allowing ${name} always`,
  allComputers: 'Every computer',
  // A bot
  botRow: (name: string) => `Let ${name} reach your other computers`,
  botHelp: (name: string, level: string) => `Read their threads, send to them and start agents there, at ${name}'s level, ${level}, or below.`,
  bot: {
    off: ['Off', 'Its tools see this computer alone'],
    read: ['Read only', 'Their threads, never send or start'],
    full: ['Read, send and start agents', 'At its own level or below, without asking'],
  } satisfies Record<BotReach, [string, string]>,
};
