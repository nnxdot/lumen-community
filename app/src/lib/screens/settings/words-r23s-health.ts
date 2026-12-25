// Settings, Health as redrawn in round 23 (lane health): the four pills (polish 14), the backups' timeline (15), the
// crash records grouped by cause (16) and the pane's … menu. Loaded with the part, never in the first script.

const n = (k: number, one: string, many: string) => `${k.toLocaleString('en-GB')} ${k === 1 ? one : many}`;
const things = (k: number) => (k === 1 ? 'one thing' : `${k} things`);

export const WR = {
  // ---------- the status line's pills (14) ----------
  status: 'How Lumen is',
  notChecked: 'Not checked yet',
  checkedAgo: (ago: string) => `Checked ${ago}`,
  toLook: (k: number) => (k === 1 ? 'One thing to look at' : `${k} things to look at`),
  wrong: (k: number) => (k === 1 ? 'One thing wrong' : `${k} things wrong`),
  fixedWeek: (k: number) => `Fixed ${things(k)} this week`,
  nothingToFix: 'Nothing to fix this week',
  notFixed: (k: number) => (k === 1 ? 'One thing not fixed' : `${k} things not fixed`),
  selfOff: 'Repair by itself is off',
  backedToday: 'Backed up today',
  backedYesterday: 'Backed up yesterday',
  backedDays: (k: number) => `Backed up ${k} days ago`,
  noBackup: 'No backup yet',
  crashesWeek: (k: number) => (k === 1 ? 'One crash this week' : `${k} crashes this week`),
  noCrashWeek: 'No crash this week',
  /** What a pill opens, for a screen reader. */
  opens: { check: 'Show the checks', fixed: 'Go to Repair by itself', backups: 'Go to Backups', crashes: 'Go to Crashes' } as Record<string, string>,
  hideChecks: 'Hide the checks',
  noResults: 'What that check found went with the engine\'s last restart. Check now looks again.',
  // ---------- by itself ----------
  byItself: 'By itself',
  lastFixed: 'Last fixed',
  lastFixedLine: (when: string, words: string) => `${when}: ${words}`,
  lastNone: 'Nothing yet. What it fixes shows here.',
  history: 'History',
  historyTitle: 'Done by itself',
  // ---------- backups (15) ----------
  keptNote: 'Every day, kept a week, then weekly for a month',
  keptLine: "Projects, threads and settings. Pairings and keys are never in one, nor are your projects' own files.",
  allBackups: (k: number) => `All backups (${k})`,
  timeline: 'Backups of the last 14 days',
  dayNone: (date: string) => `${date}: none made`,
  dayThinned: (date: string) => `${date}: not kept (older days keep one a week)`,
  dayOne: (date: string, size: string, hand: boolean) => `${date}: ${hand ? 'by hand, ' : ''}${size}. Restore…`,
  legendHand: 'Amber: by hand.',
  legendNone: 'Empty: none made that day.',
  legendThinned: 'Faint: not kept, older days keep one a week.',
  // ---------- crashes (16) ----------
  crashHead: 'Crashes',
  times: (k: number) => (k === 1 ? 'once' : k === 2 ? 'twice' : `${k.toLocaleString('en-GB')} times`),
  firstLast: (first: string, last: string) => `first ${first} · last ${last}`,
  at: (when: string) => when,
  details: 'Show the details',
  hideDetails: 'Hide the details',
  itSaid: 'Its own words',
  where: 'Where',
  stack: 'How it got there',
  buildHead: (k: number) => (k === 1 ? 'Build' : 'Builds'),
  every: 'Each time',
  more: (k: number) => `and ${n(k, 'more', 'more')}`,
  // ---------- the … menu ----------
  more_: 'More',
  addPath: 'Add lumen to PATH…',
  onPath: 'lumen in a terminal…',
  restart: "Restart Lumen's engine…",
  restartOn: (machine: string) => `Restart Lumen on ${machine}…`,
};

/**
 * What a crash was, in words: the error's own message matched against what Lumen knows it means. The message itself
 * stays one press away (Show the details). Unknown ones keep their own words, with a capital.
 */
export const CRASH_SAYS: [RegExp, string, string][] = [
  // [pattern, as the engine's, as this app's]
  [/no reactor running/i, 'A background task started before it could run', 'A background task started before it could run'],
  [/out of memory|outofmemory|kill(ed)? for memory|low memory|lowmemorykiller/i, 'The engine ran out of memory', 'The app ran out of memory'],
  [/\bANR\b|not responding/i, 'The engine stopped answering', 'The app stopped answering, so the system closed it'],
  [/renderer.*(gone|crash|died)|render process/i, 'The page stopped drawing', "The app's page stopped drawing"],
  [/database is locked|database.*busy/i, 'The database was busy for too long', 'The database was busy for too long'],
  [/unwrap\(\)`? on an? `?(None|Err)/i, "The engine met something that wasn't there", "The app met something that wasn't there"],
  [/index out of (bounds|range)/i, 'The engine reached past the end of a list', 'The app reached past the end of a list'],
  [/maximum call stack|stack overflow/i, 'Something went round in a loop until it ran out of room', 'A screen went round in a loop until it ran out of room'],
  [/SIG(ABRT|SEGV|BUS|ILL|FPE)|native code|native crash|tombstone/i, 'The engine stopped in native code', 'The app stopped in native code'],
  [/failed to fetch|network ?error|load failed/i, 'A connection failed where nothing caught it', 'A connection failed where nothing caught it'],
  [/is not a function|cannot read propert|undefined is not|null is not|is undefined|is null/i, "The engine met something that wasn't there", "A screen met something that wasn't there"],
];
