// The full usage view's words (POLISH.md 65), loaded with it. Times are worked out when the view is drawn and when
// usage changes; nothing ticks.
import type { UsageWindow } from './protocol/types';
import type { U1Meter } from './usage-u1';
import { model } from './words-usage';

const M = 60_000,
  H = 60 * M,
  D = 24 * H;
const clock = (t: number) => new Date(t).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
const day = (t: number) => new Date(t).toLocaleDateString(undefined, { weekday: 'long' });
const date = (t: number) => new Date(t).toLocaleDateString(undefined, { day: 'numeric', month: 'long' });
const span = (ms: number) => {
  const m = Math.max(1, Math.ceil(ms / M));
  return m < 60 ? `${m} m` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')} m`;
};

// Round 22 (lane usage, U1): the pop-up's short words.
const wday = (t: number) => new Date(t).toLocaleDateString(undefined, { weekday: 'short' });
const mday = (t: number) => new Date(t).toLocaleDateString(undefined, { day: 'numeric', month: 'short' });

/** A window's short name on its meter: "5 h", "Week", "Month", a model's own window by the model ("Opus"). */
export function meterLabel(w: UsageWindow): string {
  if (w.model && !w.group) return model(w.model);
  return w.name === '5h' ? '5 h' : w.name === 'week' ? 'Week' : 'Month';
}
/** The same name inside a sentence: "5 h", "week", "month", "Opus". */
const inLine = (w: UsageWindow) => (w.model && !w.group ? model(w.model) : w.name === '5h' ? '5 h' : w.name);

/** When a window comes back, short: "in 1 h 10 m" within a day, "Mon 9:00" within six days, "18 Dec" beyond. */
export function whenBack(at: number, now: number): string {
  const d = at - now;
  if (d < D) return `in ${span(d)}`;
  const midnight = new Date(at).getHours() === 0 && new Date(at).getMinutes() === 0;
  if (d < 6 * D && !midnight) return `${wday(at)} ${clock(at)}`;
  return mday(at);
}

/** One line of resets: equal times said once, in the windows' order; a window used up says "out until …".
 *  "5 h resets in 1 h 10 m · week and Opus reset Mon 9:00". */
export function resetsLine(meters: U1Meter[], now: number): string | null {
  const out = new Map<string, { names: string[]; gone: boolean; at: number }>();
  for (const m of meters) {
    const at = m.w.resetsAt;
    if (!at || at <= now) continue;
    const gone = m.left <= 0;
    // Times within a minute of each other are the same time.
    const key = `${gone}:${Math.round(at / M)}`;
    const n = inLine(m.w);
    const e = out.get(key);
    if (e) {
      if (!e.names.includes(n)) e.names.push(n);
    } else out.set(key, { names: [n], gone, at });
  }
  if (!out.size) return null;
  return [...out.values()]
    .map(({ names, gone, at }) => {
      const who = names.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}` : names[0];
      if (gone) return `${who} out until ${new Date(at).getTime() - now < D ? clock(at) : whenBack(at, now)}`;
      const t = whenBack(at, now);
      return `${who} ${names.length > 1 ? 'reset' : 'resets'} ${t}`;
    })
    .join(' · ');
}


export const WUV = {
  title: 'Usage',
  /** The command menu's line. */
  command: 'Show usage',
  /** A window's name: "5 hours", "Week", "Week, Opus", "Month". */
  long: (w: UsageWindow) => {
    const n = w.name === '5h' ? '5 hours' : w.name === 'week' ? 'Week' : 'Month';
    // r18-agyuse: a group's window is named under its group's heading, so by its length alone.
    return w.model && !w.group ? `${n}, ${model(w.model)}` : n;
  },
  /** r18-agyuse: the line under a group's name: the models that share its limits. */
  groupModels: (m: string[]) => m.join(', '),
  /** For a screen reader: a group and what is in it. */
  groupLabel: (g: string, m: string[]) => (m.length ? `${g}: ${m.join(', ')}` : g),
  showLeft: 'Left',
  showUsed: 'Used',
  shown: 'Show what is left or what is used',
  left: (n: number) => `${n}% left`,
  used: (n: number) => `${n}% used`,
  noLimit: 'It reports no limit.',
  firstRun: 'Its limits show after its first run.',
  /** "resets in 2 h 10 m, at 19:40" within a day; "resets Thursday 09:00" within six; "resets 1 December" beyond. */
  resets(at: number | undefined, now: number): string | null {
    if (!at || at <= now) return null;
    const d = at - now;
    if (d < D) return `resets in ${span(d)}, at ${clock(at)}`;
    const midnight = new Date(at).getHours() === 0 && new Date(at).getMinutes() === 0;
    if (d < 6 * D && !midnight) return `resets ${day(at)} ${clock(at)}`;
    return `resets ${date(at)}`;
  },
  /** When the figures were read: "Read just now", "Read 2 minutes ago", "Read 3 hours ago", "Read on 21 November". */
  read(at: number | undefined, now: number): string | null {
    if (!at) return null;
    const d = Math.max(0, now - at);
    if (d < M) return 'Read just now';
    if (d < H) return `Read ${Math.floor(d / M)} minute${Math.floor(d / M) === 1 ? '' : 's'} ago`;
    if (d < D) return `Read ${Math.floor(d / H)} hour${Math.floor(d / H) === 1 ? '' : 's'} ago`;
    return `Read on ${date(at)}`;
  },
  /** Beside an agent whose figures are older than the newest by an hour or more. */
  readShort(at: number, now: number): string {
    const d = Math.max(0, now - at);
    return d < D ? `read ${Math.floor(d / H)} h ago` : `read ${date(at)}`;
  },
  neverRead: 'Not read yet',
  // Round 22 (U1).
  /** The figure beside an agent's name: its tightest window. */
  fig: (n: number, used: boolean) => (used ? `${n}% used` : `${n}% left`),
  signedOut: 'Signed out',
  signIn: 'Sign in',
  notUsed: (n: number) => `${n} not used yet`,
  notUsedOpen: 'Show the agents not used yet',
  readAgain: 'Read again',
  close: 'Close',
};
