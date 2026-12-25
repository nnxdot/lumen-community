// Round 26, lane usage: the words of every limit's own reset (Sam's 37, drawing r26-notes/8-bars-usage.html) and of
// the one Spending page (Sam's 28, drawing r26-notes/4-spending.html). Times are worked out when the view is drawn and
// when usage changes; nothing ticks.
import type { UsageWindow } from './protocol/types';
import { model } from './words-usage';
import { n0, plural } from './words';

const M = 60_000,
  H = 60 * M,
  D = 24 * H;
const clock = (t: number) => new Date(t).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
const wday = (t: number) => new Date(t).toLocaleDateString(undefined, { weekday: 'short' });
const mday = (t: number) => new Date(t).toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
const span = (ms: number) => {
  const m = Math.max(1, Math.ceil(ms / M));
  return m < 60 ? `${m} m` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')} m`;
};
/** How long a window is: what a window that has not started yet resets in, counted from when it was read. */
const LENGTH: Record<string, number> = { '5h': 5 * H, week: 7 * D, month: 28 * D };

/** A limit's row label: "5 hours", "Week", "Month", or a model's own window by its model ("Opus"). */
export function rowLabel(w: UsageWindow): string {
  if (w.model && !w.group) return model(w.model);
  return w.name === '5h' ? '5 hours' : w.name === 'week' ? 'Week' : 'Month';
}

/** A limit's own reset, from its own time (Sam's 37). Close by, how long: "resets in 42 m" (a 5 hour window within
 *  an hour), "resets in 7 h 56 m" (a longer one within a day); else when: "resets 3:32 PM" (within a day), "resets
 *  Fri 3:32 PM" (within six days), "resets 18 Dec". A window not begun (nothing used, and no reset or one a whole
 *  window from when it was read) "starts when you use it"; one used up is "out until …"; one whose reset came after
 *  its figures were read "has reset since it was read". None where nothing is known. */
export function resetOf(w: UsageWindow, left: number, now: number, readAt?: number): string | null {
  const at = w.resetsAt;
  const len = LENGTH[w.name] ?? 0;
  if (left >= 100 && len && (!at || at - (readAt ?? now) >= len - 2 * M)) return WR26.notStarted;
  // Figures read before a reset that has since come (her pop-up's 5 hours, read the day before, said nothing).
  if (at && at <= now && readAt && at > readAt) return WR26.resetSince;
  if (!at || at <= now) return null;
  const d = at - now;
  const close = w.name === '5h' ? d < H : d < D;
  if (left <= 0) return `out until ${d < D ? clock(at) : d < 6 * D ? `${wday(at)} ${clock(at)}` : mday(at)}`;
  if (close) return `resets in ${span(d)}`;
  if (d < D) return `resets ${clock(at)}`;
  const midnight = new Date(at).getHours() === 0 && new Date(at).getMinutes() === 0;
  if (d < 6 * D && !midnight) return `resets ${wday(at)} ${clock(at)}`;
  return `resets ${mday(at)}`;
}

export const WR26 = {
  notStarted: 'starts when you use it',
  resetSince: 'has reset since it was read',
  /** A group of models' heading, for a screen reader and its tip: "Gemini models: Gemini 4 Neon, …". */
  groupTip: (g: string, models: string[]) => (models.length ? `${g}: ${models.join(', ')}` : g),
  /** The figure on a limit's row: "42%" in the pop-up (its switch says Left or Used), "42% left" on Spending. */
  pct: (n: number, used: boolean, long: boolean) => (long ? `${n0(n)}% ${used ? 'used' : 'left'}` : `${n0(n)}%`),
  /** For a screen reader: "Week: 78% left, resets Fri 3:32 PM". */
  rowLabel: (label: string, n: number, used: boolean, reset: string | null) => `${label}: ${n0(n)}% ${used ? 'used' : 'left'}${reset ? `, ${reset}` : ''}`,

  // Sam's 28: the one Spending page.
  range: 'Shown',
  ranges: { 1: '24 hours', 30: '30 days', 90: '90 days' } as Record<1 | 30 | 90, string>,
  budgetFor: (month: string) => `Budget for ${month}`,
  edit: 'Edit',
  setBudget: 'Set a budget',
  noBudget: 'None set',
  /** The key under the month's budget that opens the others (each project's). */
  otherBudgets: (n: number) => (n ? plural(n, 'project budget', 'project budgets') : 'Budgets for a project'),
  hideBudgets: 'Hide the other budgets',
  /** After "7 more agents" on Spending's Limits; Show all names them. */
  showOnce: ' show their limits once a run reports them.',
  showAll: 'Show all',
  showLess: 'Show less',
  /** By agent's count, said with the range when it is the last 24 hours. */
  inLast24: 'last 24 hours',
  modelsN: (n: number) => plural(n, 'model', 'models'),
};
