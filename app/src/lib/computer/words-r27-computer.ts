// r27-computer (item 76): every word of using the computer: Settings, Tools, "Use this computer", the request card,
// the live card, a thread's or bot's own setting, and the Stop pill. Plain words, whole sentences (UI-RULES.md 12).
import type { Access } from '../protocol/types';

const LEVEL: Record<string, string> = { plan: 'Plan', acceptEdits: 'Auto-edit', auto: 'Auto', fullAccess: 'Full access' };

export const WCU = {
  level: (a: Access | undefined) => LEVEL[a ?? ''] ?? 'Plan',
  // Settings, Tools
  title: 'Use this computer',
  line: 'Agents and bots can see your apps, and click and type in them, when you allow it. Off on every computer until you turn it on there.',
  switchOn: (computer: string) => `Use ${computer}`,
  turnedOn: (computer: string) => `Agents and bots can use ${computer} now, at their own level.`,
  turnedOff: (computer: string) => `No agent or bot can use ${computer} now.`,
  onlyThere: (computer: string) => `Turn it on on ${computer} itself.`,
  levelsHead: 'At each access level',
  means: { plan: 'Never', acceptEdits: 'Asks each time', auto: 'Asks once for each app in a thread', fullAccess: 'Without asking, except in the apps below' } as Record<string, string>,
  capRow: 'Use the computer at',
  capHelp: "Each agent and bot uses it at its own level. Pick a lower one for using the computer only.",
  capOwn: 'Their own level',
  capOwnSub: 'Plan, Auto-edit, Auto or Full access, as each thread or bot is set',
  capAt: (a: Access) => `${LEVEL[a]} at most`,
  alwaysAsk: 'Always ask',
  alwaysAskLine: 'Ask before each app, even at Full access.',
  neverHead: 'Never in these apps',
  addApp: 'Add an app',
  addPlace: 'App name',
  add: 'Add',
  removeNever: (app: string) => `Let agents use ${app} again`,
  alwaysHead: 'Allowed always',
  removeAlways: (app: string) => `Ask again before ${app}`,
  password: "Never types a password and never reads one off the screen. When an app asks to sign in, you're asked to do it.",
  permsHead: (computer: string) => `${computer} lets Lumen`,
  control: 'Control apps',
  controlWhat: 'Accessibility',
  see: 'See the screen',
  seeWhat: 'Screen Recording',
  allowed: 'Allowed',
  notYet: 'Not yet',
  openSettings: 'Open System Settings',
  noDriver: "This computer doesn't have Cua Driver yet, the part that sees and clicks. It comes with Lumen's next update.",
  // The request card
  useApp: (app: string) => `Use ${app}`,
  onComputer: (computer: string) => `on ${computer}`,
  wantsMore: (who: string, level: string) => `${who} asks for more than ${level} gives.`,
  alwaysAskSet: 'You set it to always ask.',
  deny: 'Deny',
  allowOnce: 'Allow once',
  allowThread: 'For this thread',
  allowAlways: (app: string) => `Always for ${app}`,
  scopeOnce: (app: string) => `Only this look and these clicks in ${app}`,
  scopeThread: (app: string) => `${app}, until the thread ends`,
  scopeAlways: (computer: string) => `Every thread on ${computer}, at its own level`,
  moreWays: 'More ways to allow',
  // The live card
  using: (app: string) => `Using ${app}`,
  stop: 'Stop',
  stopIt: (who: string, app: string) => `Stop ${who} using ${app}`,
  stopped: 'Stopped. Nothing more is done in the app.',
  picture: (app: string) => `${app} as the agent sees it`,
  // A thread's or bot's own
  rowLabel: 'Use this computer',
  rowOwn: (a: Access) => `At its level, ${LEVEL[a]}`,
  rowNever: 'Never',
  rowNeverSub: 'Not even when it asks for more',
  rowAsk: 'Always ask',
  // The pill on the screen
  pillUsing: (app: string) => `is using ${app}`,
};

// Item 99 (her pick B, one quiet line): a reply that ended on an agent's usage limit (screens/cards/LimitLine.svelte).
/** "2 h 14 m", "14 m", "under a minute", "3 days 4 h": how long until a time, in the line's own short form. */
function span(ms: number): string {
  const m = Math.max(1, Math.ceil(ms / 60_000));
  if (ms < 60_000) return 'under a minute';
  const d = Math.floor(m / 1440),
    h = Math.floor((m % 1440) / 60),
    mm = m % 60;
  if (d) return `${d} ${d === 1 ? 'day' : 'days'}${h ? ` ${h} h` : ''}`;
  return h ? `${h} h${mm ? ` ${mm} m` : ''}` : `${mm} m`;
}
export const WLIM = {
  /** "Devin's limit", the line's bold part. */
  limit: (agent: string) => `${agent}’s limit`,
  backIn: (ms: number) => `back in ${span(ms)}`,
  backLater: 'back later',
  backAt: (when: string) => `back at ${when}`,
  isBack: (agent: string) => `${agent} is back`,
  goOnLater: 'Go on when it’s back',
  goOnLaterTip: (agent: string, when: string) => `This thread goes on by itself with ${agent} at ${when}`,
  goesOnAt: (when: string) => `Goes on at ${when}`,
  cancel: 'Don’t go on by itself',
  goOn: 'Go on',
  moveTo: 'Move to',
  moveHead: 'Carry on with another agent',
  left: (pct: number) => `${pct}% left`,
  unknownLeft: 'Limit not read',
  none: 'No other agent can run this thread here.',
  /** The short message sent when the thread goes on, at the reset or with another agent. */
  goOnText: 'Go on',
  willGoOn: (agent: string, when: string) => `The thread goes on with ${agent} at ${when}.`,
  wontGoOn: 'It won’t go on by itself.',
  movedTo: (agent: string) => `Carrying on with ${agent}.`,
};
