// What a budget's crossing says, once (the `spend` event's `crossed`): loaded when one comes, not in the first script.
import type * as P from '../../protocol/types';

const money = (x: number) => `$${x.toFixed(2)}`;
/** "All agents have used 82% of this month's budget: $41.10 of $50.00." */
export function crossedWords(c: P.SpendCrossed, project?: string): string {
  const who = project ? `${project}'s agents have` : 'All agents have';
  // r11-more: a budget in tokens says tokens.
  if (c.unit === 'tokens') {
    const n = (x: number) => `${Math.round(x).toLocaleString('en-US')} tokens`;
    const used = c.spentTokens ?? 0;
    const of = c.tokens ?? 0;
    if (c.level === 'over') return `${who} used this month's budget: ${n(used)} of ${n(of)}. New turns wait until you raise it on the Spending page.`;
    return `${who} used ${Math.round((used / Math.max(1, of)) * 100)}% of this month's budget: ${n(used)} of ${n(of)}.`;
  }
  if (c.level === 'over') return `${who} spent this month's budget: ${money(c.spent)} of ${money(c.usd)}. New turns wait until you raise it on the Spending page.`;
  return `${who} used ${Math.round((c.spent / c.usd) * 100)}% of this month's budget: ${money(c.spent)} of ${money(c.usd)}.`;
}
