// Round 23 settings, lane shell: the words of the list in four groups, the Threads pane (the drawing r23-settings
// "threads", polish 5, 6 and 7) and Settings search (polish 23). Loaded with Settings, never in the first page.
import { n0, plural } from '../../words';

export const WSH = {
  // ---------- the list in four groups (drawing "nav") ----------
  groups: {
    work: 'Your work',
    here: 'This computer and yours',
    alerts: 'Alerts and money',
    help: 'Help',
  } as Record<'work' | 'here' | 'alerts' | 'help', string>,
  tabs: { threads: 'Inbox', conversations: 'Conversations', voice: 'Voice', profile: 'Profile', appearance: 'Appearance', spending: 'Spending' } as Record<string, string>,
  lines: {
    threads: 'Choose how reviews open and when threads move to Done or the archive.',
    conversations: 'Set defaults for new threads, permissions, writing and reading.',
    voice: 'Configure dictation, calls and spoken replies.',
    profile: 'Manage your identity, activity and what visitors can see.',
    appearance: 'How Lumen looks on this device.',
    spending: 'What agents cost. Kept by your computer, so every device sees the same.',
  } as Record<string, string>,

  // ---------- Threads ----------
  startsWith: 'New threads',
  around: 'Around a thread',
  voice: 'Voice & dictation',
  // 5: the defaults drawn as the message box's own bar.
  boxPh: (agent: string) => (agent ? `Message ${agent}` : 'Message the agent'),
  barHelp: 'Press a part to change it. A new thread shows what you set here.',
  agentKey: (what: string) => `Agent, model and effort for a new thread: ${what}`,
  accessKey: (level: string) => `Access for a new thread: ${level}. Choose below.`,
  firstReady: 'The first that is ready',
  firstReadyIs: (name: string) => `The first that is ready: ${name}`,
  useFirstReady: 'Use the first that is ready',
  noneReady: 'No agent is ready on this computer yet.',
  // 6: access as a ladder.
  access: 'Access',
  accessHelp: 'What the agent may do without asking you first.',
  inUse: 'In use',
  fullHere: 'Set on the computer itself.',
  // Works in (was Runs in)
  worksIn: 'Work in',
  worksInHelp: 'The agent changes the files where they are, or in a copy of its own.',
  // Around a thread: a row's own words where it had a heading before.
  readyLabel: 'Ready for review opens',
  archiveLabel: 'Archive done threads',
  spentTitle: 'Tokens and cost under each reply',
  spentHelp: 'Spending keeps its own totals either way.',
  hideHelp: 'For sharing your screen: masks your home folder, emails, keys and tokens.',
  // 7: voice you can hear in place.
  voiceRow: 'Voice and pace',
  play: 'Hear the voice',
  stop: 'Stop',
  sample: 'This is how replies sound, at this pace.',
  change: 'Change',
  voiceOf: (lang: string) => (lang ? `The voice · ${lang}` : 'The voice'),
  systemVoice: "The system's voice",
  systemVoiceLine: 'This device’s own',
  slower: 'Slower',
  faster: 'Faster',

  // ---------- Settings search (23) ----------
  results: (n: number) => (n ? plural(n, 'result', 'results') : 'No results'),
  count: n0,
};
