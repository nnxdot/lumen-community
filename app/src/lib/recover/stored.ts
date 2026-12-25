// Round 16 (recover): the app's own stored state (this device's localStorage) read once as the app starts. A key whose
// value can't be read as what the app writes there is taken out, that key alone, and the reset is listed in Health;
// every other key is left as it is. Most readers already read a bad value as nothing, but some do not (a value of
// `null` or `5` where an object was kept made `t[x] = …` throw inside an effect, and a crash record that wasn't one
// stopped Health drawing), and a value that stays bad is read bad at every start.
import { noteRecovered } from './log';

type Check = (v: unknown) => boolean;
const obj: Check = (v) => !!v && typeof v === 'object' && !Array.isArray(v);
const list =
  (item: Check): Check =>
  (v) =>
    Array.isArray(v) && v.every(item);
const num: Check = (v) => typeof v === 'number' && isFinite(v);
const crash: Check = (v) => obj(v) && typeof (v as { at?: unknown }).at === 'number' && typeof (v as { words?: unknown }).words === 'string';

/** The app's keys whose values are JSON, with what each must be. Plain-word keys read a strange word as their default. */
export const JSON_KEYS: Record<string, Check> = {
  'lumen.crashes': list(crash),
  'lumen.recovered': list(obj),
  'lumen.newthread.last': obj,
  'lumen.fresh.project': obj,
  'lumen.fresh.dismissed': obj,
  'lumen.voice': obj,
  'lumen.dots': obj,
  'lumen-next.files': obj,
  'lumen-next.files.recent': obj,
  'lumen-next.list': obj,
  'lumen-next.list-w': obj,
  'lumen-next.terminal': obj,
  'lumen-next.preview': obj,
};
/** Keys made with a prefix (one per computer, one per project). */
const PREFIXED: [string, Check][] = [['lumen.limitsTold.', obj]];
/** Keys whose values are numbers written as text. */
const NUMBER_KEYS = ['lumen.crashesSeen'];

function checkOf(key: string): Check | undefined {
  return JSON_KEYS[key] ?? PREFIXED.find(([p]) => key.startsWith(p))?.[1];
}

/** Every key of the app's that can't be read is taken out; returns the keys taken out. */
export function sweepStored(store: Storage | null = safeStore(), extra: Record<string, Check> = {}): string[] {
  if (!store) return [];
  const out: string[] = [];
  const keys: string[] = [];
  try {
    for (let i = 0; i < store.length; i++) {
      const k = store.key(i);
      if (k !== null) keys.push(k);
    }
  } catch {
    return [];
  }
  for (const key of keys) {
    const check = extra[key] ?? checkOf(key);
    const isNum = NUMBER_KEYS.includes(key);
    if (!check && !isNum) continue;
    let raw: string | null;
    try {
      raw = store.getItem(key);
    } catch {
      continue;
    }
    if (raw === null) continue;
    let good: boolean;
    if (isNum) good = num(Number(raw)) && raw.trim() !== '';
    else {
      try {
        good = check!(JSON.parse(raw));
      } catch {
        good = false;
      }
    }
    if (good) continue;
    try {
      store.removeItem(key);
      out.push(key);
    } catch {
      /* storage refused: read as before */
    }
  }
  if (out.length) noteRecovered(`What this device kept for ${out.length === 1 ? 'one setting' : `${out.length} settings`} (${out.join(', ')}) couldn't be read, so ${out.length === 1 ? 'it was' : 'they were'} reset; everything else is as it was.`);
  return out;
}

function safeStore(): Storage | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage;
  } catch {
    return null;
  }
}
