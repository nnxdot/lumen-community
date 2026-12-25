// The words of a thread's polish (POLISH.md 15, 16, 41, 45; Next/docs/reports/R4-THREAD.md). Loaded with the thread,
// not in a computer's first script. The same rules as words.ts: plain words, sentence case, no dashes or brackets
// as punctuation, straight quotes, no emoji.
import { plural } from './words';

export const WC = {
  // the turn's summary as counted icons (16)
  readN: (n: number) => `Read ${plural(n, 'file', 'files')}`,
  editedN: (n: number) => `Edited ${plural(n, 'file', 'files')}`,
  ranN: (n: number) => `Ran ${plural(n, 'command', 'commands')}`,
  // a message's actions (41)
  actions: 'Message actions',
  yours: 'Your message',
  // Round 18 (lane thread): what a screen reader says of a message on a phone or a Fold.
  holdForKeys: 'Hold for its actions',
  reply: (agent: string) => `${agent}'s reply`,
  copy: 'Copy',
  copied: 'Copied.',
  copyFailed: 'Lumen could not copy this.',
  // the pill to the live end (45)
  isWriting: (agent: string) => `${agent} is writing`,
  toEnd: 'Go to where it is writing',
  // the thread's head (15)
  head: 'About this thread',
};
