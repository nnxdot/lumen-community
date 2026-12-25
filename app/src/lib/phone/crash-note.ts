// Round 16 (lane android): how the app last went wrong on this phone, kept by the Android shell (CrashNote.kt: an
// uncaught Java error, a Rust panic, the page's renderer gone, and what Android itself recorded of the process's end:
// a native crash, an ANR, a kill for memory). Settings → Health lists them with this app's own records
// (health-crash.ts), and Copy details for a report carries the last three. Each holds a kind and a place in the code,
// never a name, a path or a thread's words. Nothing here on a computer or in a browser: there is no LumenAndroid.
import type { CrashRecord } from '../protocol/types';

type Bridge = { crashNotes?: () => string; clearCrashNotes?: () => void };

function bridge(): Bridge | undefined {
  try {
    return (globalThis as { LumenAndroid?: Bridge }).LumenAndroid;
  } catch {
    return undefined;
  }
}

/** A note as the page may show it: only the fields a record has, each of its kind. */
export function asRecord(v: unknown): CrashRecord | null {
  if (!v || typeof v !== 'object') return null;
  const o = v as Record<string, unknown>;
  if (typeof o.id !== 'string' || typeof o.at !== 'number' || typeof o.words !== 'string') return null;
  return {
    id: o.id.slice(0, 80),
    at: o.at,
    words: o.words.slice(0, 300),
    ...(typeof o.place === 'string' && o.place ? { place: o.place.slice(0, 300) } : {}),
    version: typeof o.version === 'string' ? o.version.slice(0, 40) : '',
  };
}

export function parseNotes(text: string): CrashRecord[] {
  try {
    const v = JSON.parse(text);
    return Array.isArray(v) ? v.map(asRecord).filter((r): r is CrashRecord => !!r).slice(0, 10) : [];
  } catch {
    return [];
  }
}

/** The phone's notes, newest first; none off Android. */
export function phoneCrashes(): CrashRecord[] {
  const b = bridge();
  if (typeof b?.crashNotes !== 'function') return [];
  try {
    return parseNotes(b.crashNotes());
  } catch {
    return [];
  }
}

export function clearPhoneCrashes() {
  try {
    bridge()?.clearCrashNotes?.();
  } catch {
    /* nothing to clear */
  }
}

/** For Copy details for a report: the last three, each with its date in UTC, or nothing. */
export function crashLines(notes: CrashRecord[] = phoneCrashes()): string[] {
  if (!notes.length) return [];
  const one = (c: CrashRecord) => `${new Date(c.at).toISOString().slice(0, 16).replace('T', ' ')} UTC, ${c.words}${c.place ? ` (${c.place})` : ''}${c.version ? `, ${c.version}` : ''}`;
  return [`Last crashes on this phone: ${notes.slice(0, 3).map(one).join('; ')}`];
}
