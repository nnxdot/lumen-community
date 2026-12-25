// Round 26, lane head: the thread's head on a computer, its tool switch, the Preview bar, and the Fold's and a tablet's
// list. The same rules as words.ts: plain words, sentence case, whole sentences, no dashes, no emoji.
export const WH26 = {
  /** The tool switch: the open pane's name on its key. */
  terminal: 'Terminal',
  files: 'Files',
  preview: 'Preview',
  side: 'Side by Side',
  /** The Files key's count: the files this thread changed. */
  changed: (n: number) => (n === 1 ? 'One file changed' : `${n} files changed`),
  /** The Preview bar's address: what its dot says. */
  answers: 'The page answers.',
  loading: 'The page is loading.',
  fails: 'The page does not answer.',
  /** The size switch. */
  fit: 'Fit the pane',
  phone: 'Phone',
  tablet: 'Tablet',
  /** Item 48: a device or a computer being tried again, one steady state until it is back or given up. */
  reconnecting: 'Reconnecting',
  /** The open Fold's and a tablet's list key. */
  hideList: 'Hide the thread list',
  showList: 'Show the thread list',
};
