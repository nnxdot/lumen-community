// r11-more: the words Spending's list column, its tokens and its limits add (loaded with the screens).
import { n0, plural } from '../../words';
import { tok, usd } from './words-spend';

export const WSP2 = {
  unit: 'Show in',
  dollars: '$',
  tokens: 'Tokens',
  places: 'Spending',
  rows: { month: 'This month', projects: 'By project', agents: 'By agent', limits: 'Limits', budgets: 'Budgets' },
  tokensBig: (n: number) => `${tok(n)}`,
  tokensWord: (n: number) => (n === 1 ? 'token' : 'tokens'),
  inOut: (i: number, o: number, c: number) => `${tok(i)} in · ${tok(o)} out${c ? ` · ${tok(c)} cached` : ''}`,
  cached: 'Cached',
  cachedSub: (r: number, w: number) => `${tok(r)} read · ${tok(w)} written`,
  input: 'Input',
  output: 'Output',
  projectsN: (n: number) => plural(n, 'project', 'projects'),
  agentsN: (n: number) => plural(n, 'agent', 'agents'),
  budgetsN: (n: number) => (n ? `${n0(n)} set` : 'None'),
  limitsNone: 'None read',
  limitLeft: (n: number) => `${n}% left`,
  limitUsed: (n: number) => `${n}% used`,
  limitsHelp: 'Each agent\'s plan limits, as the agent reports them. Left or Used is this device\'s choice, as in Usage.',
  dayTipTok: (day: string, n: number, k: number) => `${day}: ${plural(n, 'reply', 'replies')}, ${tok(k)} tokens`,
  money: (x: number) => usd(x),
  // budgets in tokens
  spentOfTok: (used: number, b: number) => `${tok(used)} of ${tok(b)} tokens`,
  leftTok: (x: number) => `${tok(x)} tokens left`,
  tokensAMonth: 'Tokens a month',
  notTokens: "That isn't a number of tokens, so it isn't saved.",
  tooManyTokens: 'At most 1,000,000,000,000 tokens a month.',
  inWhat: 'Counted in',
  tokensHelp: "Every token the replies reported: input, output and cache.",
  spentTokNow: (x: number) => `${tok(x)} tokens used this month so far.`,
};
