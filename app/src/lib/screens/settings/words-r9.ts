// Round 9, lane settings: the words of Settings as Sam's drawings have it (settings-polish/general-polish.png,
// polish10-computer p9 to p15, polish10-phone p7), and of what the audit asked for: What's New (SHELL-42), Licences
// and the website (SHELL-43), Snake (SHELL-44), Hide personal info (SHELL-35), plan limit alerts (SHELL-18), and the
// conversation's text (SHELL-28, PLATFORM-37). Loaded with Settings, never in the first page, except the few the
// start module and the masker need (they import only what they use). The same rules as words.ts.
import { accessName, n0, plural } from '../../words';
import type { Access } from '../../protocol/types';
import type { AgentAbility } from '../../protocol/types';
import { APP } from '../../app-name.svelte';

export const W9 = {
  // ---------- General (the drawing) ----------
  generalLine: 'How Lumen looks, and what a new thread starts with.',
  themes: { light: 'Light', dark: 'Dark', system: 'Match the system' } as Record<string, string>,
  themesPhone: { light: 'Light', dark: 'Dark', system: 'System' } as Record<string, string>,
  themePic: (name: string) => `${name}: a small picture of Lumen in it`,
  accent: 'Accent',
  appearanceHere: 'Appearance is kept on this device only.',
  newThreads: 'New threads',
  runsIn: 'Runs in',
  runsWhere: { folder: "The project's folder", worktree: 'A worktree of its own' } as Record<string, string>,
  runsHelp: { folder: 'The agent changes the files where they are.', worktree: 'Each thread on a branch of its own. You merge it when it is done.' } as Record<string, string>,
  firstReady: 'First one that is ready',
  nowIs: (name: string) => `now ${name}`,
  agentsOwn: "The agent's own",
  nameHelp: (host: string) => (host ? `What your other devices call it. The system's own name is ${host}.` : 'What your other devices call it.'),
  rename: 'Rename',
  renameTitle: 'Rename this computer',
  renameHelp: 'Phones and the lists show this name.',
  // ---------- the conversation's text (PLATFORM-37, SHELL-28) ----------
  textHead: 'Text in threads',
  size: 'Text size',
  sizeHelp: "What agents and you write in a thread. Lumen's own words keep their size.",
  sizes: { s: 'Small', m: 'Default', l: 'Large', xl: 'Larger' } as Record<string, string>,
  codeSize: 'Code size',
  codeHelp: 'Code and commands inside a thread.',
  face: 'Typeface',
  faceHelp: 'For what is written in a thread.',
  faces: { sans: 'Figtree', mono: 'JetBrains Mono', serif: 'Serif' } as Record<string, string>,
  resetText: 'Reset text',
  textReset: 'Text is back to its first size and face.',
  sample: 'The retry now waits `min(base * 2 ** n, cap)`, and `n != 0 -> wait` keeps the first try quick.',
  // ---------- Hide personal info (SHELL-35) ----------
  privacyHead: 'Screen sharing',
  hide: 'Hide personal info',
  hideHelp: 'Masks your home folder, email addresses, keys and tokens wherever Lumen shows them. Copy keys still copy the real text.',
  hideOnSay: 'Personal info is hidden on this device.',
  // ---------- the phone's sheets ----------
  choose: (what: string) => what,
  // ---------- Agents (p10, phone p7) ----------
  startsOn: 'Starts on',
  itsOwn: 'Its own',
  itsOwnIs: (model: string) => `Its own: ${model}`,
  itsOwnEffort: 'Its own effort',
  effortIs: (x: string) => `${x[0].toUpperCase()}${x.slice(1)} effort`,
  afterFirstRun: 'Limits show after its first run',
  noModels: 'Its own choice of model',
  noAgents: 'No agent was found on this computer. Install one, then check again.',
  notHere: 'Not on this computer',
  runThen: 'run it in a terminal, then',
  runThenPhone: (computer: string) => `Run this on ${computer || 'the computer'}, then check again.`,
  signInOwn: 'Sign in with its own program, then',
  atLevel: (l: Access) => `At ${accessName(l)}:`,
  checkAgain: 'Check again',
  /** p10: "Not through Lumen" said as what it means. */
  missingControls: (can: AgentAbility[]) => CANT_ORDER.filter(key => !can.includes(key)).map(key => CONTROL_NAMES[key]!),
  cant: (can: AgentAbility[]) => {
    const missing = CANT_ORDER.filter((a) => !can.includes(a)).map((a) => CANT[a]);
    if (!missing.length) return '';
    const list = missing.length > 1 ? `${missing.slice(0, -1).join(', ')} or ${missing[missing.length - 1]}` : missing[0];
    return `Through Lumen it can't ${list}.`;
  },
  // ---------- Devices, the pairing card (p9) ----------
  pairText: 'Open Lumen on the phone and scan this code. The phone can then answer requests and questions away from the desk.',
  worksFor: (mins: number) => (mins > 0 ? `Works once, for ${plural(mins, 'more minute', 'more minutes')}` : 'Works once, for under a minute'),
  waiting: 'waiting for the phone',
  lastsTip: (t: string) => `The code works once, until ${t}.`,
  onNetworkHere: (name: string) => `Phones on the same network reach ${name} here.`,
  addresses: (n: number) => plural(n, 'address', 'addresses'),
  // ---------- About (p11) ----------
  upToDate: 'Up to date',
  looked: (ago: string) => `looked ${ago}`,
  neverLooked: 'not looked yet',
  checkNow: 'Check now',
  updateReady: (v: string) => `${v} is ready`,
  updateOut: (v: string) => `${v} is out`,
  checking: 'Looking',
  versionLine: (v: string, build: string | null, day: string) => [v, build ? `build ${build}` : '', `preview, built ${day}`].filter(Boolean).join(' · '),
  name: 'Name',
  system: 'System',
  lumen: 'Lumen',
  lumenLine: (running: string, agents: number) => [running, plural(agents, 'agent found', 'agents found')].filter(Boolean).join(' · '),
  copyText: 'Versions and this computer, ready to paste. No paths or names.',
  whatsNew: "What's new",
  licences: 'Licences',
  licencesLine: 'The fonts, icons and libraries Lumen is built on, each with its licence.',
  website: 'Website',
  websiteLine: 'lumen.nnx.fyi',
  moreHead: 'More',
  get whatsNewLine() {
    return `What has come to ${APP.name} lately.`;
  },
  openData: 'Open the data folder',
  /** "macOS on Apple silicon", "Windows on x64", "Linux on Arm". */
  systemIs: (os: string, arch: string) => {
    const a = /^(aarch64|arm64)$/.test(arch) ? (os === 'macOS' ? 'Apple silicon' : 'Arm') : /^(x86_64|amd64|x64)$/.test(arch) ? (os === 'macOS' ? 'Intel' : 'x64') : arch;
    return a ? `${os} on ${a}` : os;
  },
  // ---------- What's New (SHELL-42) ----------
  get newTitle() {
    return `What's new in ${APP.name}`;
  },
  newContinue: 'Continue',
  // ---------- Licences (SHELL-43) ----------
  licTitle: 'Licences',
  get licIntro() {
    return `${APP.name} is built on these. Each is used under the licence named.`;
  },
  licGroups: { fonts: 'Fonts and icons', app: "The app's libraries", rust: "The engine's and the shell's libraries" } as Record<string, string>,
  licCount: (n: number) => plural(n, 'library', 'libraries'),
  licFind: 'Find a library',
  licNone: (q: string) => `No library matches "${q}".`,
  licOpen: (name: string) => `Open ${name}'s page`,
  licLoading: 'Reading the list.',
  licThisTheme: 'This theme',
  // ---------- Snake (SHELL-44) ----------
  snake: 'Snake',
  score: (n: number) => `Score ${n0(n)}`,
  snakeHelp: 'The arrow keys, or swipe.',
  snakeHelpTouch: 'Swipe on the board.',
  snakeStart: 'An arrow key starts it.',
  snakeStartTouch: 'A swipe on the board starts it.',
  snakeOver: 'Game over.',
  snakeWon: 'You filled the whole board.',
  again: 'Again',
  close: 'Close',
  // ---------- a project's memory (p12) ----------
  moveNote: 'Move',
  // ---------- Keys (p14) ----------
  keysGroups: { list: 'In the Inbox and the lists', request: 'On a request, a question or a failure', box: 'In a thread and its message box', any: 'Anywhere' } as Record<string, string>,
  or: 'or',
  // ---------- Notifications (p15, SHELL-18) ----------
  quietRow: 'Quiet hours',
  quietHelp: "No notices between these times on the computer's clock.",
  to: 'to',
  fromLabel: 'Quiet from',
  toLabel: 'Quiet until',
  get noteLine1() {
    return `None come for the thread you are looking at, one marked done or snoozed, or while ${APP.name} is in front.`;
  },
  noteLine2: 'Every device paired with this computer follows these.',
  limitsHead: 'Plan limits',
  limits: 'Plan limit alerts',
  limitsHelp: "When an agent's plan limit passes 80%, and again at 95%. Kept on this device.",
  limitSay: (agent: string, pct: number, win: string) => `${agent} has used ${n0(pct)}% of its ${win} limit.`,
  limitWins: { '5h': '5-hour', week: 'weekly', month: 'monthly' } as Record<string, string>,
  limitResets: (resets: string) => ` It ${resets}.`,
};

const CONTROL_NAMES: Partial<Record<AgentAbility, string>> = {
  steer: 'Steering during a run', images: 'Image input', fork: 'Session forks', files: 'File attachments', effort: 'Effort selection',
};
const CANT: Partial<Record<AgentAbility, string>> = {
  steer: 'be told anything while it works',
  images: 'see pictures as pictures',
  fork: 'fork its own session',
  files: 'take attached files',
  effort: 'take an effort level',
};
const CANT_ORDER: AgentAbility[] = ['steer', 'images', 'fork', 'files', 'effort'];

/** Keys (p14): grouped by where they work, two keys for one thing on one row. `mod` is ⌘ on a Mac, Ctrl elsewhere;
 *  `|` between keys reads "or", `+` holds them together. */
export const KEY_GROUPS: { id: string; icon: string; rows: [keys: string[][], what: string][] }[] = [
  {
    id: 'list',
    icon: 'list-checks',
    rows: [
      [[['↓', '↑']], 'Move the selection'],
      [[['→'], ['←']], "Next group in the Inbox, or back to this group's first row"],
      [[['Shift', '↓'], ['Shift', '↑']], 'Pick rows as it moves'],
      [[['Ctrl', 'Shift', 'X']], 'Pick this row'],
      [[['Ctrl', 'Shift', 'E']], 'Done'],
      [[['Enter'], ['mod O']], 'Open a review\'s thread'],
    ],
  },
  {
    id: 'request',
    icon: 'shield',
    rows: [
      [[['Ctrl', 'Shift', 'A']], 'Allow, as far as the Allow key says, or send the answer'],
      [[['Ctrl', 'Shift', 'D']], 'Deny'],
      [[['Ctrl', 'Shift', '1–9']], 'Pick the scope of a request (1–3) or an answer'],
      [[['Ctrl', 'Shift', 'Y']], 'Retry what failed'],
    ],
  },
  {
    id: 'box',
    icon: 'message-square',
    rows: [
      [[['Enter']], 'Send; while a request waits, deny it with these words'],
      [[['Shift', 'Enter']], 'A new line'],
      [[['/']], 'Commands and saved prompts'],
      [[['@']], 'A file in the project'],
      [[['↑']], 'What you sent before, in an empty box'],
      [[['Ctrl', 'Shift', 'M']], 'Mark a review file viewed and go to the next'],
      [[['Ctrl', 'Shift', 'L']], 'Comment on the current review file'],
      [[['mod P']], 'Go to a file'],
      [[['Ctrl', '`']], 'The terminal'],
    ],
  },
  {
    id: 'any',
    icon: 'command',
    rows: [
      [[['mod K'], ['mod T']], 'Search and every command'],
      [[['mod N']], 'New thread'],
      [[['mod B'], ['mod \\']], 'Hide or show the thread list'],
      [[['mod /']], 'These keys'],
      [[['Esc']], 'Back, or leave a field'],
    ],
  },
];

/** What's New (SHELL-42): what has come to Lumen Next lately, newest first. EDITION goes up by one each time this
 *  list changes, so it shows once more on each device that has used Lumen. */
export const WHATS_NEW_EDITION = 3;
export const WHATS_NEW: { icon: string; title: string; text: string }[] = [
  { icon: 'refresh-cw', title: 'Choose Stable or Beta for each device', text: 'Open Settings → About to change channels, read release notes or roll back a live update. Beta feedback shows you exactly what will be sent.' },
  { icon: 's9-eye-off', title: 'Analytics are opt-in and off by default', text: 'To help the Lumen team find bugs, turn on Share crash and usage analytics in Settings → Health or About. Each device starts off, even after an update.' },
  { icon: 's9-gauge', title: 'What you can choose to share', text: 'Crash types, code location IDs and usage counts include your OS, build, agent, provider, model and access level. Reports exclude chats, files, logs and account or device IDs. Turn sharing off to clear unsent counts.' },
  { icon: 's9-type', title: 'More room to write', text: 'On desktop, your draft has the full width of the composer, with Send below. View all keeps previews in place, and updates use one button.' },
];
