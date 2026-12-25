// Round 24 (item 5, Sam: "start editing text file, unfold or fold, progress gone"): what was typed into a file and not
// saved, and which file the phone's or the Fold's Files page shows, kept in this device's storage, so an app the
// system restarted or killed brings her back to the file with her text and "Unsaved". Small and short-lived:
//
//   lumen-next.files.kept   { v: 1, drafts: { "<threadId>\n<path>": { base, text, at } }, open: { page, file, at } | null,
//                             modes: { "<threadId>\n<path>": { mode, at } } }
//
// A draft is kept only while it differs from the file it began from, is dropped on Save and Cancel, and at most
// DRAFTS of them (the newest) and BYTES of text in all are kept; one older than a week is let go. Nothing here is
// sent anywhere.
//
// Round 26 (lane head, C2; build 16 on the Fold: "a saved file reopens in Read mode after the app is killed"): how
// each file was left is kept too (`modes`): its source shown rather than read ('source'), or open for typing ('edit',
// also before anything is typed, and again after a Save that left it open). Read, the default, is not written. At
// most MODES of them, the newest, and none older than a week. And the page's own time is brought up to date when the
// app goes to the background, so a file she had open for longer than FRESH still comes back after the system kills
// the app.
import type * as P from '../../protocol/types';

export const KEPT = 'lumen-next.files.kept';
export const DRAFTS = 12;
export const BYTES = 1_500_000;
export const WEEK = 7 * 24 * 3600_000;
/** The page reopens by itself only with a draft in it, or when it was shown this recently (a fold, a quick kill). */
export const FRESH = 10 * 60_000;
export const MODES = 40;
/** How a file was left: its source shown, or open for typing. Read is the default and is not kept. */
export type FileMode = 'source' | 'edit';

export interface KeptDraft {
  base: P.FileRead | null;
  text: string;
  at: number;
}
export interface KeptOpen {
  page: string;
  file: string | null;
  at: number;
}
interface Kept {
  v: 1;
  drafts: Record<string, KeptDraft>;
  open: KeptOpen | null;
  modes: Record<string, { mode: FileMode; at: number }>;
}

const isRead = (b: unknown): b is P.FileRead => !!b && typeof b === 'object' && typeof (b as P.FileRead).version === 'string' && typeof (b as P.FileRead).kind === 'string';

/** What storage holds, checked field by field: anything this build cannot read is dropped, never trusted. */
export function readKept(raw: string | null, now = Date.now()): Kept {
  const out: Kept = { v: 1, drafts: {}, open: null, modes: {} };
  let v: unknown;
  try {
    v = JSON.parse(raw || 'null');
  } catch {
    return out;
  }
  if (!v || typeof v !== 'object') return out;
  const o = v as Record<string, unknown>;
  if (o.drafts && typeof o.drafts === 'object')
    for (const [k, d] of Object.entries(o.drafts as Record<string, unknown>)) {
      if (!k.includes('\n') || !d || typeof d !== 'object') continue;
      const x = d as Record<string, unknown>;
      if (typeof x.text !== 'string' || typeof x.at !== 'number' || now - x.at > WEEK) continue;
      if (x.base !== null && !isRead(x.base)) continue;
      out.drafts[k] = { base: (x.base as P.FileRead | null) ?? null, text: x.text, at: x.at };
    }
  const op = o.open as Record<string, unknown> | null | undefined;
  if (op && typeof op === 'object' && typeof op.page === 'string' && op.page && (op.file === null || typeof op.file === 'string') && typeof op.at === 'number')
    out.open = { page: op.page, file: (op.file as string | null) ?? null, at: op.at };
  if (o.modes && typeof o.modes === 'object')
    for (const [k, m] of Object.entries(o.modes as Record<string, unknown>)) {
      if (!k.includes('\n') || !m || typeof m !== 'object') continue;
      const x = m as Record<string, unknown>;
      if ((x.mode !== 'source' && x.mode !== 'edit') || typeof x.at !== 'number' || now - x.at > WEEK) continue;
      out.modes[k] = { mode: x.mode, at: x.at };
    }
  return out;
}

/** The newest drafts that fit, as written. */
export function trimKept(k: Omit<Kept, 'modes'> & { modes?: Kept['modes'] }): Kept {
  const all = Object.entries(k.drafts).sort((a, b) => b[1].at - a[1].at);
  const drafts: Record<string, KeptDraft> = {};
  let bytes = 0;
  for (const [key, d] of all.slice(0, DRAFTS)) {
    const n = d.text.length + (d.base?.text?.length ?? 0);
    if (bytes + n > BYTES) continue;
    bytes += n;
    drafts[key] = d;
  }
  const modes = Object.fromEntries(
    Object.entries(k.modes ?? {})
      .sort((a, b) => b[1].at - a[1].at)
      .slice(0, MODES),
  );
  return { v: 1, drafts, open: k.open, modes };
}

let state: Kept | null = null;
function now(): Kept {
  if (!state) {
    try {
      state = readKept(localStorage.getItem(KEPT));
    } catch {
      state = { v: 1, drafts: {}, open: null, modes: {} };
    }
  }
  return state;
}
let timer: ReturnType<typeof setTimeout> | null = null;
/** Written a moment after the last keystroke, and at once when the app goes to the background. */
function write(soon = true) {
  if (timer) clearTimeout(timer);
  timer = null;
  const go = () => {
    timer = null;
    try {
      state = trimKept(now());
      if (!Object.keys(state.drafts).length && !state.open && !Object.keys(state.modes).length) localStorage.removeItem(KEPT);
      else localStorage.setItem(KEPT, JSON.stringify(state));
    } catch {
      /* no storage, or full: kept for as long as the app runs */
    }
  };
  if (soon) timer = setTimeout(go, 300);
  else go();
}
if (typeof document !== 'undefined')
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState !== 'hidden') return;
    // Round 26 (C2): the page she is on is as fresh as the moment the app left the screen (a kill comes after).
    if (state?.open) {
      state.open.at = Date.now();
      write(false);
    } else if (timer) write(false);
  });
if (typeof window !== 'undefined') window.addEventListener('pagehide', () => timer && write(false));

/** The drafts kept from before, for the in-memory map at its start. */
export function keptDrafts(): [string, { base: P.FileRead | null; text: string }][] {
  return Object.entries(now().drafts).map(([k, d]) => [k, { base: d.base, text: d.text }]);
}
/** A draft changed: kept while it differs from its file, dropped once it is the same again. */
export function keepDraft(key: string, d: { base: P.FileRead | null; text: string }) {
  const k = now();
  if (d.text === (d.base?.text ?? null)) {
    if (!(key in k.drafts)) return;
    delete k.drafts[key];
  } else k.drafts[key] = { base: d.base, text: d.text, at: Date.now() };
  write();
}
export function dropDraft(key: string) {
  const k = now();
  if (!(key in k.drafts)) return;
  delete k.drafts[key];
  write(false);
}
/** The phone's or the Fold's Files page: which thread's, and which file it shows (null: the tree), or none. */
export function keepOpen(page: string | null, file: string | null) {
  const k = now();
  const was = k.open;
  if (!page) {
    if (!was) return;
    k.open = null;
  } else {
    if (was && was.page === page && was.file === file) return;
    k.open = { page, file, at: Date.now() };
  }
  write(false);
}
/** The page to bring back at start: one with a draft in its file, or one shown a moment ago. */
export function keptOpen(at = Date.now()): KeptOpen | null {
  const k = now();
  const o = k.open;
  if (!o) return null;
  const draft = o.file !== null && `${o.page}\n${o.file}` in k.drafts;
  return draft || at - o.at < FRESH ? o : null;
}
/** Round 26 (C2): how this file was left ('source', 'edit'), or null for Read. */
export function keptMode(key: string): FileMode | null {
  return now().modes[key]?.mode ?? null;
}
/** Round 26 (C2): how a file is left now; null (Read) forgets it. Written at once: a kill may come any moment. */
export function keepMode(key: string, mode: FileMode | null) {
  const k = now();
  if (!mode) {
    if (!(key in k.modes)) return;
    delete k.modes[key];
  } else {
    if (k.modes[key]?.mode === mode) return;
    k.modes[key] = { mode, at: Date.now() };
  }
  write(false);
}
/** For tests: forget what was read. */
export function resetKept() {
  if (timer) clearTimeout(timer);
  timer = null;
  state = null;
}
