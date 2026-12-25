// r12-settings: Spending's counters for the last days and the graphs above By project and By agent.
import { plural } from '../../words';
import { tok, usd, WSP } from './words-spend';

export const WSP12 = {
  day: 'Last 24 hours',
  days30: 'Last 30 days',
  days90: 'Last 90 days',
  figures: 'The last 24 hours, 30 and 90 days, and this month',
  replies: (n: number) => plural(n, 'reply', 'replies'),
  trend: (what: string) => `${what}, the last 30 days`,
  rest: 'The rest',
  dayLine: (t: number, parts: [string, number][], money: boolean) =>
    parts.length ? `${WSP.dayShort(t)}: ${parts.map(([n, v]) => `${n} ${money ? usd(v) : tok(v)}`).join(' · ')}` : WSP.dayNone(t),
  more: (n: number) => `and ${n} more`,
};
