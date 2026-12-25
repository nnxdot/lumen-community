// r24-usage, item 14: the report's last 24 hours (`hourly`, PROTOCOL: SpendHourly) in the shape the by-day chart
// draws (a bar a "day" from `start`, here an hour), every instance of an agent folded into one, with each agent's
// whole 24 hours for By agent. An engine before it sends none: Spending then offers 30 and 90 days only.
import type * as P from '../../protocol/types';
import { foldRows, foldSeries } from '../../agent-colour';

export interface HourlyView extends P.SpendDaily {
  totals: P.SpendRow[];
}

export function hourlyOf(r: P.SpendReport): HourlyView | undefined {
  const h = r.hourly;
  if (!h || h.hours <= 0) return undefined;
  return { start: h.start, days: h.hours, agents: foldSeries(h.agents), replies: h.replies, totals: foldRows(h.totals) };
}
