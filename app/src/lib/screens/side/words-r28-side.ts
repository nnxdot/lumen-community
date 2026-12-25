// Round 28 (lane side, item 108, way B): the words of Side by Side's tabs in the window's bar. The same rules as
// words.ts: plain words, sentence case, no dashes, no emoji.
export const WS28 = {
  /** The row of tabs, one per column. */
  tabs: 'Threads in Side by Side',
  /** A tab's name for a screen reader and its tip: the thread's title, then its state. */
  tab: (title: string, state: string) => (state ? `${title}, ${state}` : title),
  tabTip: 'Press for its tools. Drag to move it.',
  /** The + key after the tabs. */
  add: 'Add a thread',
  moveLeft: 'Move it left',
  moveRight: 'Move it right',
  run: 'Run',
  more: 'More',
};
