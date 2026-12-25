// This app's own crash records (HEALTH.md, SHELL-41): an error that reached the page's top (one no screen caught) is
// kept on this device, scrubbed (the message's first line with Hide personal info's rules, and only the file name and
// line of where it happened), the last 10. The next start says so once; Settings, Health lists them, and the
// diagnostics file carries them. Never a thread's words: only what the error itself said.
import type { CrashRecord } from '../../protocol/types';
import { mask } from './privacy-mask';
import { APP_VERSION } from '../../state/settings';
import { clearPhoneCrashes, phoneCrashes } from '../../phone/crash-note';
import { farWords } from '../../offline/far-error';

const KEY = 'lumen.crashes';
const SEEN = 'lumen.crashesSeen';
const MOST = 10;

function read(): AppCrash[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    if (!Array.isArray(v)) return [];
    // A stack is only ever a short list of short words (round 23); anything else kept here is left out.
    return v.map((c) => {
      if (!c || typeof c !== 'object' || !('stack' in c)) return c;
      const { stack, ...rest } = c as AppCrash;
      const ok = Array.isArray(stack) ? stack.filter((x) => typeof x === 'string').map((x) => x.slice(0, 120)).slice(0, 8) : [];
      return ok.length ? { ...rest, stack: ok } : rest;
    });
  } catch {
    return [];
  }
}
function write(v: AppCrash[]) {
  try {
    localStorage.setItem(KEY, JSON.stringify(v.slice(0, MOST)));
  } catch {
    /* no storage: nothing is kept */
  }
}

/** A message as a record may keep it: one line, no link, no path, nothing shaped like a key. */
export function scrub(text: string): string {
  const line = String(text ?? '').split('\n')[0];
  const bare = line.replace(/\b[a-z][a-z0-9+.-]*:\/\/[^\s'"`)]+/gi, '‹a link›').replace(/(?:[A-Za-z]:|~)?[\\/][^\s'"`:)]*[\\/][^\s'"`:)]+/g, '‹a path›');
  return mask(bare).slice(0, 300);
}

/** Where, as a file name and line: never its folder or the page's address. */
export function placeOf(file?: string, line?: number): string | undefined {
  if (!file) return undefined;
  const name = file.split(/[\\/?#]/).filter(Boolean).filter((x) => /\.[a-z]+$/i.test(x)).pop();
  return name ? `${name}${line ? `:${line}` : ''}` : undefined;
}

/**
 * Round 23 (lane health): how it got there, from an error's stack: each frame as a file name and line only (placeOf's
 * rule, never a folder, an address or a function's name), the first 8, the same one in a row once.
 */
export function stackOf(stack?: string): string[] | undefined {
  if (!stack) return undefined;
  const out: string[] = [];
  for (const line of String(stack).split('\n').slice(0, 40)) {
    const m = /\(?((?:[a-z][a-z0-9+.-]*:\/\/)?[^\s()]+?):(\d+)(?::\d+)?\)?\s*$/i.exec(line.trim());
    const at = m ? placeOf(m[1], Number(m[2])) : undefined;
    if (at && out[out.length - 1] !== at) out.push(at);
    if (out.length >= 8) break;
  }
  return out.length ? out : undefined;
}

/** A record of this app's, with how it got there when the error said (round 23). */
export type AppCrash = CrashRecord & { stack?: string[] };

/** Round 28 (Sam's 121): who is told when a record is kept, so Health open now shows it in place. */
const told = new Set<() => void>();
export function onCrash(fn: () => void): () => void {
  told.add(fn);
  return () => void told.delete(fn);
}

export function recordCrash(words: string, place?: string, stack?: string[]) {
  // Round 28 (Sam's 120): another computer that can't be reached is no crash of this app.
  if (farWords(words)) return;
  const all = read();
  const w = scrub(words);
  // The same error again within a minute is one record.
  if (all[0] && all[0].words === w && Date.now() - all[0].at < 60_000) return;
  all.unshift({ id: `ui-${Date.now().toString(36)}`, at: Date.now(), words: w || 'an error with no words', ...(place ? { place } : {}), ...(stack?.length ? { stack: stack.slice(0, 8) } : {}), version: APP_VERSION } as AppCrash);
  write(all);
  for (const fn of told) fn();
}

export function appCrashes(): AppCrash[] {
  // Round 16: with the Android shell's own notes of a crash (phone/crash-note.ts); none elsewhere.
  // Round 28 (Sam's 120): records an older build kept of a far computer that couldn't be reached are left out.
  return [...read(), ...phoneCrashes()].filter((c) => !farWords(c.words)).sort((a, b) => b.at - a.at);
}
export function clearAppCrashes() {
  write([]);
  clearPhoneCrashes();
}
/** When Settings, Health was last open (or the start's notice was given). */
export function seenAt(): number {
  try {
    return Number(localStorage.getItem(SEEN) ?? 0) || 0;
  } catch {
    return 0;
  }
}
export function markCrashesSeen() {
  try {
    localStorage.setItem(SEEN, String(Date.now()));
  } catch {
    /* no storage */
  }
}
