// Round 13 (lumen-next-drawings/r13-bots-spending): the words of This month redrawn: the month first, one by-day chart
// by agent, projects and agents as ranked rows, the limits beside them with the agents that have said none on one line,
// and the one-day and empty cases. Loaded with Spending.
import { n0, plural } from '../../words';
import { monthName, tok, usd } from './words-spend';

const list = (xs: string[]) => (xs.length > 1 ? `${xs.slice(0, -1).join(', ')} and ${xs.at(-1)}` : (xs[0] ?? ''));
const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const day = (t: number) => `${new Date(t).getDate()} ${monthName(t).slice(0, 3)}`;

export const WSP13 = {
  replies: (n: number) => plural(n, 'reply', 'replies'),
  onPace: (n: number, x: number) => `${plural(n, 'reply', 'replies')} · on pace for ${usd(x)}`,
  noReplies: 'No replies yet',
  byDay: 'By day',
  d30: '30 days',
  d90: '90 days',
  range: 'Days shown',
  rest: 'The rest',
  chosen: (t: number, today: boolean, total: string, n: number, parts: string[], more: number) =>
    `${today ? 'Today' : DAYS[new Date(t).getDay()]}, ${day(t)} · ${total} · ${plural(n, 'reply', 'replies')}${parts.length ? ` · ${parts.join(', ')}${more ? `, ${n0(more)} more` : ''}` : ''}`,
  nothingThatDay: (t: number, today: boolean) => `${today ? 'Today' : DAYS[new Date(t).getDay()]}, ${day(t)} · nothing`,
  dayLabel: day,
  today: 'Today',
  projectsN: (n: number) => plural(n, 'project', 'projects'),
  agentsN: (n: number) => plural(n, 'agent', 'agents'),
  saysTokens: (n: number) => `${plural(n, 'reply', 'replies')} · tokens only, no cost`,
  tokens: (n: number) => `${tok(n)} tokens`,
  inProject: 'A thread started in a project is counted under it.',
  limits: 'Limits',
  left: 'Left',
  used: 'Used',
  leftUsed: 'Show what is left or what is used',
  pctLeft: (n: number) => `${n0(n)}% left`,
  pctUsed: (n: number) => `${n0(n)}% used`,
  moreAgents: (n: number) => `${plural(n, 'more agent', 'more agents')}`,
  showOnce: (names: string[]) => ` show their limits once a run reports them: ${list(names)}.`,
  noneYet: 'No agent has reported its limits yet.',
  eachOnce: (names: string[]) => ` Each shows them here once a run reports them: ${list(names)}.`,
  noLimits: (names: string[]) => ` ${list(names)} ${names.length === 1 ? 'reports' : 'report'} no limits.`,
  tokensIn: (t: number) => `Tokens in ${monthName(t)}`,
  tokensToday: 'Tokens today',
  inAll: (n: number) => `${tok(n)} in all`,
  in: 'In',
  out: 'Out',
  cache: 'Read from cache',
  // the first days
  todayBig: 'Today',
  firstDay: (n: number) => `${plural(n, 'reply', 'replies')} · the first day Lumen counted`,
  allOfIt: 'Last 30 and 90 days, this month so far',
  allToday: (x: string) => `All of it today: ${x}`,
  noMoney: "No agent reported a cost, so it's counted in tokens",
  last30: 'The last 30 days',
  daysWith: (n: number) => `${plural(n, 'day', 'days')} with replies`,
  todayByAgent: 'Today, by agent',
  chartLater: 'The by-day chart starts once three days have replies; until then each day shows like this.',
  // empty
  nothing: (t: number) => `Nothing spent in ${monthName(t)} yet`,
  nothingSub: "Each reply's use shows here once its agent reports it: dollars where the agent reports a cost, tokens where it reports only tokens.",
  newThread: 'New thread',
  figures: 'This month and the last days',
};
