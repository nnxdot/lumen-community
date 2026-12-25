// Round 16 (recover): what this device's app recovered from by itself, kept on this device (`lumen.recovered`, the
// last 30) and listed in Settings → Health beside what the engine recovered. Each is one sentence a person reads, and
// when; never a path, a link or anything shaped like a key (the crash records' scrub, health-crash.ts `scrub`).
// The mask is loaded when something is first noted (rarely), so it stays out of a computer's first script (pperf's cap).

/** health-crash.ts `scrub`, here without that module's imports (Settings' state and words), which would otherwise
 *  come into a computer's first script with the boundaries. */
function scrub(mask: (s: string) => string, text: string): string {
  const line = String(text ?? '').split('\n')[0];
  const bare = line.replace(/\b[a-z][a-z0-9+.-]*:\/\/[^\s'"`)]+/gi, '‹a link›').replace(/(?:[A-Za-z]:|~)?[\\/][^\s'"`:)]*[\\/][^\s'"`:)]+/g, '‹a path›');
  return mask(bare).slice(0, 300);
}

export interface Recovered {
  id: string;
  at: number;
  words: string;
}
const KEY = 'lumen.recovered';
const MOST = 30;

function read(): Recovered[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    return Array.isArray(v) ? v.filter((r) => r && typeof r === 'object' && typeof r.at === 'number' && typeof r.words === 'string') : [];
  } catch {
    return [];
  }
}

const listeners = new Set<() => void>();
/** Health hears of each new one while it is open. */
export function onRecovered(fn: () => void) {
  listeners.add(fn);
  return () => void listeners.delete(fn);
}

let noted: Promise<void> = Promise.resolve();
/** When every recovery noted so far is kept (the tests wait on it). */
export const whenNoted = () => noted;

/** One recovery, said once: the same words again within a minute are not kept twice. Kept once the mask has loaded,
 *  in the order they were noted. */
export function noteRecovered(words: string): Promise<void> {
  noted = noted
    .then(() => import('../screens/settings/privacy-mask'))
    .then(({ mask }) => keep(scrub(mask, words)), () => keep(String(words ?? '').split('\n')[0].replace(/[\\/]\S+/g, '‹a path›').slice(0, 300)))
    // A listener that throws never stops the ones noted after it.
    .catch(() => {});
  return noted;
}

function keep(w: string) {
  const all = read();
  if (all[0] && all[0].words === w && Date.now() - all[0].at < 60_000) return;
  all.unshift({ id: `r-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`, at: Date.now(), words: w });
  try {
    localStorage.setItem(KEY, JSON.stringify(all.slice(0, MOST)));
  } catch {
    /* no storage: nothing is kept */
  }
  for (const l of listeners) l();
}

export function recoveredHere(): Recovered[] {
  return read();
}
export function clearRecovered() {
  try {
    localStorage.removeItem(KEY);
  } catch {
    /* no storage */
  }
  for (const l of listeners) l();
}

/** Diagnostics include only the fixed reconnect message and its timestamp,
 * never arbitrary local recovery text or anything from a request. */
export function liveReconnects(): { at: number; seconds: number }[] {
  return read().flatMap(({ at, words }) => {
    const m = /^Live updates reconnected (\d{1,9}) s after two unanswered checks\.$/.exec(words);
    if (!m || !Number.isFinite(new Date(at).getTime())) return [];
    return [{ at, seconds: Number(m[1]) }];
  }).slice(0, 10);
}
