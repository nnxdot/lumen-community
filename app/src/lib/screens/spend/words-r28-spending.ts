// Round 28, lane spending: the words of the calmer Spending page (Sam's 110, way A of r28-notes/25-spending.html) and
// of the budgets set in place in Settings → Spending (Sam's 115). Loaded with Spending and with Settings' pane.
import { n0, plural } from '../../words';
import { monthName, tok, usd } from './words-spend';

const list = (xs: string[]) => (xs.length > 1 ? `${xs.slice(0, -1).join(', ')} and ${xs.at(-1)}` : (xs[0] ?? ''));
/** Most names said in the quiet limits line before the rest are counted. */
const NAMES = 4;

export const WR28 = {
  // the range
  monthSoFar: (t: number) => `${monthName(t)} so far`,
  ranges: { 1: '24 hours', 30: '30 days', 90: '90 days' } as Record<1 | 30 | 90, string>,
  /** The period a figure covers, inside a sentence. */
  period: (range: 'month' | 1 | 30 | 90, t: number) =>
    range === 'month' ? `${monthName(t)} so far` : range === 1 ? 'the last 24 hours' : `the last ${range} days`,
  /** The same, as a heading's note. */
  periodShort: (range: 'month' | 1 | 30 | 90, t: number) =>
    range === 'month' ? `${monthName(t)} so far` : range === 1 ? 'Last 24 hours' : `Last ${range} days`,
  // the headline
  tokensWord: 'tokens',
  repliesIn: (n: number, period: string) => `${plural(n, 'reply', 'replies')} in ${period}`,
  onPace: (x: number) => `on pace for ${usd(x)}`,
  firstDay: 'the first day Lumen counted',
  // the tokens line
  tokensLine: 'Tokens',
  // where it went
  where: 'Where it went',
  by: 'Show by',
  agent: 'Agent',
  model: 'Model',
  project: 'Project',
  otherProjects: 'Other projects',
  otherAgents: 'Other agents',
  showMore: (n: number) => `Show ${n0(n)} more`,
  showFewer: 'Show fewer',
  together: (x: string) => `${x} together`,
  under1: '<1%',
  tokensOnly: 'tokens only',
  nothingHere: (period: string) => `Nothing counted in ${period}.`,
  rowTip: (name: string, replies: number | undefined, inOut: string) => [name, replies === undefined ? '' : plural(replies, 'reply', 'replies'), inOut].filter(Boolean).join(' · '),
  // the limits
  limits: 'Limits',
  firstStop: 'The one that stops each agent first',
  pct: (n: number, used: boolean) => `${n0(n)}% ${used ? 'used' : 'left'}`,
  allLimits: (name: string) => `All of ${name}'s limits`,
  notYet: (names: string[]) => {
    const shown = names.length > NAMES ? [...names.slice(0, NAMES - 1), `${n0(names.length - NAMES + 1)} more`] : names;
    return `${list(shown)} ${names.length === 1 ? "hasn't" : "haven't"} reported limits yet.`;
  },
  noLimits: (names: string[]) => `${list(names)} ${names.length === 1 ? 'reports' : 'report'} no limits.`,
  // the line to Settings
  budgetsIn: 'Budgets are set in Settings → Spending',
  budgetNow: (used: string, of: string) => `${used} of the ${of} budget used.`,
  budgetPast: 'The budget is past 80%.',
  budgetReached: 'The budget is reached: new turns wait.',

  // Settings → Spending, the budgets in place (Sam's 115)
  budgets: 'Budgets',
  budgetsHelp: 'A warning at 80%. At the budget, new turns wait until you raise it or the month ends. Leave a field empty for no budget.',
  inWhat: 'Budgets in',
  dollars: '$',
  tokens: 'Tokens',
  allAgents: 'All agents',
  eachProject: 'A budget for each project',
  set: 'Set',
  save: 'Save',
  remove: 'Remove',
  none: 'None',
  nowIs: (x: string) => `Now ${x}`,
  amountOf: (name: string) => `Monthly budget for ${name}`,
  spentThisMonth: (x: string) => `${x} this month`,
  nothingThisMonth: 'Nothing this month',
  spentOf: (used: string, of: string) => `${used} of ${of}`,
  pastWarn: 'past 80%',
  reached: 'reached, new turns wait',
  usd: (x: number) => usd(x),
  tok: (x: number) => `${tok(x)} tokens`,
  moreProjects: (n: number) => `Show ${plural(n, 'more project', 'more projects')}`,
  fewerProjects: 'Show fewer projects',
  noProjects: 'Projects you add show here, each with its own budget.',
  saved: 'Budget saved.',
  gone: 'Budget taken off.',
};
