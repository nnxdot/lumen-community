// The terminal's screens with xterm.js and both stylesheets, loaded together the first time a terminal is opened. As
// files of their own (`?url`), so no page carries them before then (lazy.svelte.ts says why).
import type { Component } from 'svelte';
import xtermCss from '@xterm/xterm/css/xterm.css?url';
import terminalCss from './terminal.css?url';

const sheets = new Map<string, Promise<void>>();
function sheet(href: string) {
  let p = sheets.get(href);
  if (!p) {
    p = new Promise<void>((ok) => {
      const l = document.createElement('link');
      l.rel = 'stylesheet';
      l.href = href;
      l.onload = l.onerror = () => ok();
      document.head.append(l);
    });
    sheets.set(href, p);
  }
  return p;
}
const css = () => Promise.all([sheet(xtermCss), sheet(terminalCss)]);

let pane: Promise<Component<{ id: string }>> | null = null;
let page: Promise<Component<{ id: string }>> | null = null;
/** The computer's pane below the conversation. */
export const loadPane = () => (pane ??= Promise.all([import('./TerminalPane.svelte'), css()]).then(([m]) => m.default));
/** The page on a phone and a Fold. */
export const loadPage = () => (page ??= Promise.all([import('./TerminalPage.svelte'), css()]).then(([m]) => m.default));
