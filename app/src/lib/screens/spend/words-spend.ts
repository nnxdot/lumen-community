// The Spending page, a thread's usage, the budgets and the line over the message box (PROTOCOL-2.md, "Spend and
// budgets"): every sentence they show. Loaded with them, not in the first script (the store's few words are in
// store.svelte.ts). Money is what the agents said; tokens where an agent says no money. Never a price Lumen made up.
import { dot, n0, plural } from '../../words';

/** Dollars as a person reads them: cents; a tenth of a cent under one cent; "under $0.01" for less. */
export function usd(x: number): string {
  if (x <= 0) return '$0.00';
  if (x < 0.001) return 'under $0.01';
  if (x < 0.01) return `$${x.toFixed(3)}`;
  if (x >= 10_000) return `$${n0(Math.round(x))}`;
  return `$${x.toFixed(2).replace(/\B(?=(\d{3})+(?!\d))/g, ',')}`;
}
/** Tokens, short: 940, 12k, 1.4M. */
export function tok(n: number): string {
  if (n < 1000) return n0(n);
  if (n < 1e6) return `${Math.round(n / 1000)}k`;
  if (n < 1e9) return `${(n / 1e6).toFixed(n < 1e7 ? 1 : 0).replace(/\.0$/, '')}M`;
  return `${(n / 1e9).toFixed(n < 1e10 ? 1 : 0).replace(/\.0$/, '')}B`;
}
const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
export const monthName = (t: number) => MONTHS[new Date(t).getMonth()];
const short = (t: number) => `${new Date(t).getDate()} ${monthName(t).slice(0, 3)}`;

export const WSP = {
  title: 'Spending',
  back: 'Back',
  loading: 'Reading what the agents spent…',
  failed: "Lumen couldn't read the spending. It asks again when you come back.",
  tryAgain: 'Try again',
  // the figures
  thisMonth: (t: number) => `${monthName(t)} so far`,
  today: 'Today',
  forecast: 'Forecast',
  forecastSub: (perDay: number, t: number) => `At ${usd(perDay)} a day, for all of ${monthName(t)}`,
  noForecast: 'A forecast after the first day',
  noPriced: 'Once a reply reports what it cost',
  replies: 'Replies',
  repliesSub: (priced: number, all: number) => (priced === all ? `${n0(all)} with a cost` : `${n0(priced)} of ${n0(all)} with a cost`),
  tokens: 'Tokens',
  tokensSub: (inp: number, out: number) => `${tok(inp)} in · ${tok(out)} out`,
  // budgets
  budgets: 'Budgets',
  budgetHelp: 'A warning at 80%. At the budget, new turns wait until you raise it or the month ends.',
  allAgents: 'All agents',
  setAll: 'Set a monthly budget',
  forProject: 'For a project',
  setOne: 'Set a budget',
  change: 'Change',
  noBudgets: 'No budget set. Agents keep working whatever they spend.',
  spentOf: (spent: number, b: number) => `${usd(spent)} of ${usd(b)}`,
  left: (x: number) => `${usd(x)} left`,
  over: (x: number) => `${usd(x)} over`,
  levelWarn: 'Past 80%',
  levelOver: 'Reached: new turns wait',
  onPace: (x: number) => `On pace for ${usd(x)}`,
  // the chart
  byDay: 'By day',
  dayTip: (t: number, x: number, n: number) => `${short(t)}: ${usd(x)}, ${plural(n, 'reply', 'replies')}`,
  dayTipTokens: (t: number, n: number, k: number) => `${short(t)}: ${plural(n, 'reply', 'replies')}, ${tok(k)} tokens, no cost reported`,
  dayNone: (t: number) => `${short(t)}: nothing`,
  dayShort: short,
  // breakdowns
  byProject: 'By project',
  byAgent: 'By agent',
  byModel: 'By model',
  costliest: 'Costliest threads',
  noProject: 'No project',
  goneProject: 'A removed project',
  goneThread: 'A deleted thread',
  untitled: 'Untitled thread',
  noModel: 'Model not named',
  tokensOnly: (k: number) => `${tok(k)} tokens`,
  rowSub: (n: number, k: number) => dot(plural(n, 'reply', 'replies'), `${tok(k)} tokens`),
  // the empty and quiet states
  nothing: 'Nothing spent this month yet',
  nothingSub: 'What each reply uses shows here once an agent reports it.',
  unpriced: (n: number) =>
    `${plural(n, 'reply', 'replies')} came from agents that report tokens and no cost, so ${n === 1 ? "it isn't" : "they aren't"} in the dollar figures.`,
  calendar: (name: string) => `Counted by ${name}, on its calendar.`,
  // the budget's editor
  editAll: 'Monthly budget for all agents',
  editProject: (name: string) => `Monthly budget for ${name}`,
  editHelp: "A warning at 80%. Once it's reached, new turns wait until you raise it or the month ends.",
  dollars: 'Dollars a month',
  notNumber: "That isn't an amount of dollars, so it isn't saved.",
  tooMuch: 'At most $1,000,000 a month.',
  save: 'Save',
  remove: 'Remove',
  cancel: 'Cancel',
  pickProject: 'Budget for which project?',
  saved: 'Budget saved.',
  gone: 'Budget taken off.',
  spentNow: (x: number) => `${usd(x)} spent this month so far.`,
  spentOfNow: (x: number, b: number) => `${usd(x)} of ${usd(b)} spent this month so far.`,
  // a thread's usage
  usageTitle: 'Usage of this thread',
  usageKey: 'Usage',
  context: 'Context',
  contextFull: (pct: number) => `${pct}% full`,
  contextOf: (used: number, size: number) => `${tok(used)} of ${tok(size)} tokens`,
  contextNone: (agent: string) => `${agent} hasn't reported how full its context is.`,
  contextLow: 'Past 85%, the agent has little room left. A fresh thread with a recap helps.',
  cost: 'Cost',
  thisThread: 'This thread',
  monthThread: (t: number) => `In ${monthName(t)}`,
  noCost: (agent: string) => `${agent} reports tokens, not cost.`,
  tokensTitle: 'Tokens',
  input: 'Input',
  output: 'Output',
  cacheRead: 'Read from cache',
  cacheWrite: 'Written to cache',
  repliesCounted: (n: number) => plural(n, 'reply', 'replies'),
  since: (t: number) => `since ${short(t)}`,
  session: 'Session',
  copy: 'Copy',
  copied: 'Copied the session.',
  nextReply: 'Next reply',
  estimate: (x: number, n: number, own: boolean) => `About ${usd(x)}, from ${n0(n)} recent ${own ? 'replies in this thread' : 'replies like it in this project'}`,
  noUsage: 'Nothing counted yet. What each reply uses shows here once its agent reports it.',
  openSpending: 'Open Spending',
  done: 'Done',
  // the line over the message box
  sendCost: (x: number, n: number) => `About ${usd(x)} for this reply, from ${plural(n, 'recent reply', 'recent replies')} like it`,
  sendCostTip: 'What the last replies like this one cost, as the agent reported. A guess, not a price.',
  // Settings
  settingsTitle: 'Spending and limits',
  settingsHelp: 'Budgets are kept by this computer, so every device sees the same.',
};
