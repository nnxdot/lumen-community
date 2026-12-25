// r24-usage, item 14 (her-spending-range.png: "add a 24 hour one"): the words of Spending's 24 hours, by the hour.
import { n0, plural } from '../../words';

const hour = (t: number) => new Date(t).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });

export const WU24 = {
  h24: '24 hours',
  byHour: 'By hour',
  last24: 'Last 24 hours',
  now: 'Now',
  hourLabel: hour,
  /** Under the chart: the hour alone ("3 PM", "15"), so six fit a phone. */
  hourMark: (t: number) => new Date(t).toLocaleTimeString([], { hour: 'numeric' }),
  chosen: (t: number, now: boolean, total: string, n: number, parts: string[], more: number) =>
    `${now ? 'This hour' : `${hour(t)} to ${hour(t + 3_600_000)}`} · ${total} · ${plural(n, 'reply', 'replies')}${parts.length ? ` · ${parts.join(', ')}${more ? `, ${n0(more)} more` : ''}` : ''}`,
  nothingThatHour: (t: number, now: boolean) => `${now ? 'This hour' : `${hour(t)} to ${hour(t + 3_600_000)}`} · nothing`,
  nothing24: 'Nothing in the last 24 hours',
};
