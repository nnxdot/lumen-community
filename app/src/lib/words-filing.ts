// Round 9, lane inbox: the words of archive, tags, folders, picking several threads, inbox zero said once and
// Settings' archive rule. Said only by parts that load later; the few a first script says are words-filing-first.ts.
import { n0 } from './words';
import { WF1 } from './words-filing-first';

const many = (n: number, one: string, more: string) => (n === 1 ? `1 ${one}` : `${n0(n)} ${more}`);

export const WF = {
  ...WF1,
  // the Threads list's groups
  noFolder: 'Not in a folder',
  open: 'Open',
  closed: 'Closed',
  // a thread's menu
  archive: 'Archive',
  unarchive: 'Unarchive',
  archiveBusy: 'It can be archived once its agent has replied.',
  tags: 'Tags',
  newTag: 'New tag',
  addTag: 'Add a tag',
  toNewFolder: 'Put it in a new folder',
  newTagText: "Find a thread by its tags in the Inbox filter.",
  tagHint: 'bug, release, spike',
  folder: 'Folder',
  newFolder: 'New folder',
  folderHint: 'Name',
  outOfFolder: 'Take it out of the folder',
  renameFolder: 'Rename the folder',
  removeFolder: 'Remove the folder',
  removeFolderText: (n: number) => `${many(n, 'thread stays', 'threads stay')} in the project, out of the folder.`,
  select: 'Select',
  deselect: 'Deselect',
  // toasts
  archivedOne: 'Archived.',
  unarchivedOne: 'Brought back.',
  archivedN: (n: number) => `Archived ${n0(n)}.`,
  doneN: (n: number) => `Marked ${n0(n)} done.`,
  snoozedN: (n: number, until: string) => `Snoozed ${n0(n)} until ${until}.`,
  tagged: (t: string) => `Tagged #${t}.`,
  untagged: (t: string) => `Took off #${t}.`,
  inFolder: (f: string) => `Moved to ${f}.`,
  outOfIt: 'Out of the folder.',
  // picking several
  selected: (n: number) => `${n0(n)} selected`,
  clear: 'Clear the selection',
  someBusy: (n: number) => `${many(n, 'thread is', 'threads are')} still working or waiting on you.`,
  pickHint: 'Ctrl or Shift and a click, or X, picks more.',
  pickHintMac: '⌘ or Shift and a click, or X, picks more.',
  // the filter
  tagsHead: 'Tags',
  // inbox zero
  zeroSentence: 'You have seen every change. When an agent asks, replies or fails, it shows here.',
  // Settings → General
  archiving: 'Archiving',
  archiveRule: 'Archive threads',
  archiveHelp: 'Pinned threads, and threads still working or waiting on you, stay.',
  never: 'Never',
  whenDone: 'When it moves to Done',
  afterDays: 'After a few quiet days',
  after: 'After',
  days: (n: number) => (n === 1 ? '1 day' : `${n} days`),
  ruleText: {
    off: 'Threads stay in the list until you archive them.',
    whenDone: 'Once its agent has replied and you have seen the reply, by leaving the thread or marking it done. A thread you bring back stays until something new happens in it.',
    afterDays: 'Threads with nothing new for that long. A thread you bring back stays until something new happens in it.',
  },
};
