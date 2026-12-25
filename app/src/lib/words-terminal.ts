// The words of a terminal in a thread (PROTOCOL-2.md). The same rules as words.ts: plain words, sentence case, whole
// sentences, no dashes or brackets as punctuation, straight quotes, no emoji. Small: the More menu's item and the key's
// name are in the first script with it.
import type { Os } from './platform';

export const WT = {
  terminal: 'Terminal',
  openTerminal: 'Open the terminal',
  /** The key that shows and hides the terminal: Control and the backquote, on a Mac too. */
  key: (os: Os) => (os === 'mac' ? '⌃`' : 'Ctrl `'),
  hide: 'Hide the terminal',
  newTerminal: 'New terminal',
  close: 'Close this terminal',
  copy: 'Copy',
  paste: 'Paste',
  clear: 'Clear',
  more: 'More for this terminal',
  resize: 'Drag to change the terminal\'s height',
  tabs: 'Terminals',
  /** A tab: "zsh", or "zsh 2" for the second with the same shell. */
  tab: (shell: string, n: number) => (n > 1 ? `${shell} ${n}` : shell),
  ended: (code?: number) => (code === undefined ? 'The shell has ended.' : `The shell has ended with exit code ${code}.`),
  starting: 'Starting the shell.',
  gone: 'This terminal was closed.',
  where: (cwd: string) => `In ${cwd}`,
  cannot: 'The terminal could not start.',
  full: 'This thread has four terminals open. Close one to start another.',
  copied: 'Copied.',
  nothingSelected: 'Select some text in the terminal first.',
  pasteByKey: (os: Os) => `Lumen cannot read the clipboard here. Paste with ${os === 'mac' ? '⌘V' : 'Ctrl V'}.`,
  notTaking: 'The shell is not taking what is typed. It may be busy.',
  // the phone's row of keys
  keys: 'Keys a phone keyboard lacks',
  esc: 'Esc',
  tabKey: 'Tab',
  ctrl: 'Ctrl',
  ctrlOn: 'Ctrl is held for the next key',
  left: 'Left',
  right: 'Right',
  up: 'Up',
  down: 'Down',
  back: 'Back to the thread',
};
