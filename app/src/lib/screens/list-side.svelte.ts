// Round 11 (lane r11-bar), round 12 (lane r12-shell): the thread list on a computer, its width, and when it is out of
// the window. Round 12 changed two things. A pane beside the thread (Preview, Files, a side chat, Side by Side) no
// longer puts the list aside: the list keeps its width and the thread and the pane share what is left. And the list's
// width is the person's (dragged at its right edge, ListEdge.svelte), remembered per window size class.
//
// The list is out of the window when the person hid it (the key at the left of the thread's bar, or Ctrl B / Ctrl \;
// remembered on this device), or when the window cannot hold the list at its least beside what the detail needs (the
// thread alone, or the thread and a pane at their least): it folds by itself, and comes back by itself when the pane
// closes or the window grows, unless the person hid it. Pressing a place never hides it. Small: in the first script.
import type { App } from '../state/app.svelte';
import { pvAside } from '../preview/open.svelte';
import { fs } from './files/open.svelte';
import { sidePane } from './side/pane.svelte';
import { split } from './side/split-ids.svelte';
import { ghAside } from './git/gh-links.svelte';

const KEY = 'lumen-next.list';
const WKEY = 'lumen-next.list-w';
export const WLS = { hide: 'Hide the thread list', show: 'Show the thread list', keys: 'Hide or show the thread list', edge: 'Resize the thread list' };

/** The list's least width: the narrowest at which everything in it still shows whole (the places row with every place,
 *  a row's title, time and badges, the filter row's keys, the foot with the computers' key and Settings), measured
 *  with `checks/r12-measure.mjs`, demo and worst-case data. Windows and Linux: 382, where the Inbox's tabs with a
 *  three-figure count meet the project picker. A Mac: 426, where the title row starts after the window's buttons
 *  (shell.ts's 78 px) and the place on screen, Schedules the longest, keeps its whole name. */
export const LIST_LEAST = 382;
export const LIST_LEAST_MAC = 426;
export const listLeast = (os: string) => (os === 'mac' ? LIST_LEAST_MAC : LIST_LEAST);
/** The thread alone at its least: the message box keeps its keys on one row (round 11's 492). */
export const THREAD_LEAST = 492;
/** The thread beside a pane at its least, and a pane's least (round 11's numbers). */
export const THREAD_BESIDE = 280;
export const PANE_LEAST = 320;
/** Side by Side at its least: two columns of 300 (it goes two by two under that), with its 8 px gaps. */
export const SPLIT_LEAST = 2 * 300 + 24;
/** The list's most, as a share of the window. */
export const LIST_SHARE = 0.45;
/** A peek over the thread leaves this much of the window beside it. */
const PEEK_GAP = 56;

function kept(): boolean {
  try {
    return JSON.parse(localStorage.getItem(KEY) || 'null')?.hidden === true;
  } catch {
    return false;
  }
}
function keptW(): Record<string, number> {
  try {
    const v = JSON.parse(localStorage.getItem(WKEY) || 'null');
    const out: Record<string, number> = {};
    if (v && typeof v === 'object') for (const k of ['m', 'l', 'xl']) if (typeof v[k] === 'number' && isFinite(v[k])) out[k] = Math.round(v[k]);
    return out;
  } catch {
    return {};
  }
}
const winNow = () => (typeof document === 'undefined' ? 1200 : document.documentElement.clientWidth || innerWidth);

/** `hidden`: the person hid the list; `narrow`: the window cannot hold the list beside the detail (it folds);
 *  `peek`: shown over the thread while folded. */
export const listSide = $state({ hidden: kept(), narrow: false, peek: false });
/** `win`: the window's width (kept by Host on resize); `w`: the person's width per size class; `drag`: a drag is on. */
export const listW = $state({ win: winNow(), w: keptW(), drag: false });

function save() {
  try {
    localStorage.setItem(KEY, JSON.stringify({ hidden: listSide.hidden }));
  } catch {
    /* no storage: kept for this session only */
  }
}
export function saveW() {
  try {
    localStorage.setItem(WKEY, JSON.stringify(listW.w));
  } catch {
    /* no storage: kept for this session only */
  }
}

/** The window's size class: the list's width is remembered for each (the steps of the default width). */
export const sizeClass = (win: number) => (win < 1600 ? 'm' : win < 2000 ? 'l' : 'xl');
/** The list's width before the person drags it: 428 under 1,600, 480 to 1,999, 520 from 2,000 (round 10). */
export const defaultW = (win: number) => (win < 1600 ? 428 : win < 2000 ? 480 : 520);

/** A page whose left column is the thread list (not Bots, Schedules, Spending, the Repository or a review's files). */
// Round 13 (lane bots, Sam's 15): Bots' list folds and comes back as the threads' does; beside it at 620 px a bot's
// head was left 258 px and ran under the window's keys.
export const listPage = (app: App) =>
  app.layout === 'computer' && app.view !== 'git' && app.nav !== 'schedules' && app.nav !== 'spend' && !app.review?.columnShown;

/** A pane beside the selected thread (Preview, Files, a side chat or, round 16, a GitHub link's page). */
export function paneOpen(app: App): boolean {
  return pvAside.on || fs.aside || ghAside.on || (!!app.sel && sidePane.owner === app.sel);
}

/** What the detail needs beside the list: the thread alone, the thread and a pane, or Side by Side, at their least. */
export function detailLeast(app: App): number {
  if (!listPage(app)) return THREAD_LEAST;
  if (split.ids.length) return SPLIT_LEAST;
  return paneOpen(app) ? THREAD_BESIDE + PANE_LEAST : THREAD_LEAST;
}

/** The list's most in a window: a share of it, and never leaving the thread less than its least. */
export const listMost = (win: number, least: number) => Math.max(least, Math.min(Math.round(win * LIST_SHARE), win - THREAD_LEAST));
/** The person's width for this window, within the least and the most. */
export function wantW(win: number, least: number): number {
  const w = listW.w[sizeClass(win)] ?? defaultW(win);
  return Math.min(listMost(win, least), Math.max(least, w));
}

/** The list's width as drawn now, and whether it folds: it narrows (never under its least) while a pane needs the room,
 *  and folds when even its least does not fit. Folded, a peek over the thread is the person's width. */
export function listLayout(app: App): { w: number; fold: boolean } {
  const win = listW.win;
  const least = listLeast(app.os);
  const want = wantW(win, least);
  const room = win - detailLeast(app);
  // A page with a list of its own (Schedules, Spending, the Repository, Bots, a review's files) never folds it.
  if (!listPage(app)) return { w: Math.max(least, Math.min(want, room)), fold: false };
  if (room < least) return { w: Math.max(least, Math.min(want, win - PEEK_GAP)), fold: true };
  return { w: Math.min(want, room), fold: false };
}

/** Sets the person's width for this window's size class (a drag, the edge's keys); `null` puts the default back. */
export function setListW(px: number | null, least: number, keep = true) {
  const c = sizeClass(listW.win);
  if (px === null) delete listW.w[c];
  else listW.w[c] = Math.round(Math.min(listMost(listW.win, least), Math.max(least, px)));
  if (keep) saveW();
}

/** The list hidden by the person or folded by the window. */
export const listOut = () => listSide.hidden || (listSide.narrow && !listSide.peek);

/** Whether the list shows now, for the key's words. */
export const listShown = () => !listOut();

/** The key and Ctrl B: shows the list when it is out, hides it when it shows. */
export function toggleList(app: App) {
  if (!listPage(app)) return;
  if (!listShown()) {
    listSide.hidden = false;
    if (listSide.narrow) listSide.peek = true;
  } else if (listSide.narrow) listSide.peek = false;
  else listSide.hidden = true;
  save();
}
