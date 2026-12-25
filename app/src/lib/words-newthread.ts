// Round 9, lane newthread: New thread as one message box, search that shows where it was said, search filters, find
// in a thread, and mentioning a thread with "@". Plain words, sentence case (UI-RULES §12).
import type { FilterKey } from './newthread/filters';

export const WN = {
  // ---------- New thread ----------
  more: 'Attach, saved prompts and files',
  attach: 'Attach files',
  /** The joined chip: where it works and on which computer. */
  whereOn: (machine: string, where?: string) => (where ? `${machine} · ${where}` : machine),
  whereOnKey: (what: string) => `Where it works: ${what}`,
  projectFolder: 'project folder',
  ownWorktree: 'own worktree',
  ownFolder: 'a folder of its own',
  whereHead: 'Where it works',
  onHead: 'On',
  runsIn: 'Runs in',
  computer: 'Computer',
  /** Round 22 (Sam): the project menu's last item, opening Add a project for the thread being written. */
  newProject: 'New project…',
  // ---------- search ----------
  threadsSayIt: 'Threads that say it',
  threads: 'Threads',
  recent: 'Recent',
  you: 'You',
  move: 'move',
  open: 'open',
  close: 'close',
  filter: 'filter',
  searchThreads: 'Search threads',
  clear: 'Clear',
  nothing: 'No thread matches.',
  nothingFiltered: 'No thread matches these filters.',
  tryFewer: 'Try fewer words, or take a filter away.',
  removeFilter: (f: string) => `Remove ${f}`,
  filtersLabel: 'Filters',
  keyHint: {
    agent: 'Which agent',
    project: 'Which project',
    on: 'Which computer',
    is: "What state it's in",
    has: 'Changes or a pull request',
    tag: 'Which tag',
  } satisfies Record<FilterKey, string>,
  addFilter: (k: string) => `Filter by ${k}`,
  valueHint: (k: string, v: string) => `${k}:${v}`,
  stateWord: {
    unread: 'Unread',
    working: 'Working',
    'needs-you': 'Needs you',
    failed: 'Failed',
    done: 'Done',
    archived: 'Archived',
  } as Record<string, string>,
  // ---------- find in a thread ----------
  find: 'Find in thread',
  findPlaceholder: 'Find in this thread',
  prev: 'Previous match',
  next: 'Next match',
  of: (n: number, all: number) => `${n} of ${all}`,
  none: 'No match',
  notLoaded: 'Earlier messages are not loaded, so they are not searched.',
  loadEarlier: 'Load them',
  closeFind: 'Close',
  // ---------- @ a thread ----------
  threadItem: 'Thread',
  mentionDetail: (parts: string[]) => parts.filter(Boolean).join(' · '),
  openMention: (t: string) => `Open ${t}`,
  mentionTip: 'Its last answer and changed files go with the message',
  stateNew: 'New',
  stateDone: 'Done',
  stateWorking: 'Working',
  stateNeeds: 'Needs you',
};
