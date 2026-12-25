// Round 26, lane thread: a step's long path, command or search opened in full; a request once answered as one receipt
// line where it was asked (item 11, drawing 1-notice-head.html, choice A), and the line above the message box that
// names the next thread that needs her.
import type { Scope } from './protocol/types';

export const WR26 = {
  /** A cut path, command or search: its row opens to it whole. */
  showWhole: (what: string) => `Show all of ${what}`,
  hideWhole: (what: string) => `Hide all of ${what}`,
  copyWhole: 'Copy',
  copied: 'Copied.',
  /** The receipt: what was decided, where. */
  allowedIn: (place?: string) => (place ? `Allowed in ${place}` : 'Allowed'),
  denied: 'Denied',
  /** While it waits for the computer: allowed (or denied) once, and where it goes. */
  allowedOnce: 'Allowed once',
  allowedThread: 'Allowed in this thread',
  allowedProject: (p?: string) => (p ? `Always allowed in ${p}` : 'Always allowed in this project'),
  deniedWaits: 'Denied',
  goesTo: (computer: string) => `Goes to ${computer} when it is back, if it still asks the same.`,
  sending: (computer: string) => `Going to ${computer} now.`,
  notSent: 'Not sent.',
  /** An Always: what it covers (RequestPending.always) and where: "Allowed npm test commands in IDA." */
  allowedVerb: 'Allowed',
  allowedFilesIn: 'Allowed files in',
  inThread: 'in this thread',
  inProject: (p?: string) => (p ? `in ${p}` : 'in this project'),
  commandsIn: (where: string) => `commands ${where}.`,
  coveredIn: (where: string) => `${where}.`,
  exactOnly: (where: string) => `${where}, this exact request only.`,
  carriesOn: (agent: string) => `${agent} carries on.`,
  /** The small tag for how long it was allowed; `short` where the line already says where ("Always"). */
  tag: (s: Scope | undefined, project?: string, short = false): string =>
    short && (s === 'thread' || s === 'project') ? 'Always' : s === 'thread' ? 'Always, this thread' : s === 'project' ? (project ? `Always, ${project}` : 'Always, this project') : s === 'computer' ? 'Always, that computer' : s === 'read' ? 'Read only' : 'Once',
  undo: 'Undo',
  undoTip: 'Ask again next time',
  undone: 'It will ask again next time.',
  cancel: 'Cancel',
  /** The line above the message box: the next thread that needs her. */
  nextAsks: (agent: string, what: string) => `${agent} asks to ${what}`,
  nextNeeds: (agent: string, kind: string) => `${agent}'s ${kind}`,
  openNext: (words: string) => `Open it: ${words}`,
} as const;
