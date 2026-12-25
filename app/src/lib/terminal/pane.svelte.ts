// Which threads show their terminal and how tall it is, remembered on this device; and the phone's terminal page.
// Small on purpose: it is in the first script for the key that opens a terminal and for Back on a phone. Everything
// else of the terminal (xterm.js, its state, its screens) loads the first time one is opened.
import type { App } from '../state/app.svelte';

const KEY = 'lumen-next.terminal';
/** Threads remembered at most; the oldest is forgotten first. */
const KEEP = 200;

interface Kept {
  open: Record<string, 1>;
  h: Record<string, number>;
}
function load(): Kept {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) || 'null');
    if (v && typeof v === 'object') return { open: v.open && typeof v.open === 'object' ? v.open : {}, h: v.h && typeof v.h === 'object' ? v.h : {} };
  } catch {
    /* none kept, or no storage */
  }
  return { open: {}, h: {} };
}

export const term = $state({
  ...load(),
  /** The thread whose terminal page is open on a phone or a Fold. */
  page: null as string | null,
  /** When the terminal on screen was last asked to take the keyboard's focus (ms). */
  focus: 0,
});

function trim(r: Record<string, unknown>) {
  const ks = Object.keys(r);
  for (let i = 0; i < ks.length - KEEP; i++) delete r[ks[i]];
}
function save() {
  trim(term.open);
  trim(term.h);
  try {
    localStorage.setItem(KEY, JSON.stringify({ open: term.open, h: term.h }));
  } catch {
    /* no storage: kept for this session only */
  }
}

export function paneOpen(id: string) {
  return !!term.open[id];
}
export function showPane(id: string, on: boolean) {
  if (on) {
    delete term.open[id];
    term.open[id] = 1;
  } else delete term.open[id];
  save();
}
export function paneHeight(id: string): number | undefined {
  return term.h[id];
}
export function setPaneHeight(id: string, px: number) {
  delete term.h[id];
  term.h[id] = Math.round(px);
  save();
}

/** More's Terminal, and Ctrl+`: a computer opens the thread with its terminal below; a phone and a Fold its page. */
export function openTerminal(app: App, id: string) {
  if (!app.has('terminal')) return;
  if (app.layout !== 'computer') {
    term.page = id;
    term.focus = Date.now();
    return;
  }
  if (app.view !== 'thread' || app.sel !== id) app.openThread(id);
  showPane(id, true);
  term.focus = Date.now();
}

/** Ctrl+` on a computer: the selected thread's terminal shows, or hides when it has the focus. */
export function toggleTerminal(app: App) {
  const id = app.sel;
  if (!id || !app.has('terminal') || app.layout !== 'computer') return;
  const shown = paneOpen(id) && app.view === 'thread';
  const inside = !!(document.activeElement as HTMLElement | null)?.closest?.('.xterm');
  if (shown && inside) {
    showPane(id, false);
    return;
  }
  openTerminal(app, id);
}

/** Back on a phone: the terminal page closes first. */
export function closeTerminalPage() {
  if (!term.page) return false;
  term.page = null;
  return true;
}
