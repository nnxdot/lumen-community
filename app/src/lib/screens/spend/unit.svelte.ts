// r11-more: Spending in dollars or in tokens, a preference of this device ("lumen.spend.unit"), and the place's
// chosen row on a computer. Until she chooses, a month in which replies were counted and none said money shows
// tokens (most people pay by plan, not by the dollar, so $0.00 says nothing); otherwise dollars.
// Round 26 (Sam's 28): one Spending page, no chosen row; the range (24 hours, 30 or 90 days) is in its bar beside the
// unit and changes the whole page, for this session.
// Round 28 (Sam's 110, way A): the month so far is a range too, and the first one shown; the range drives the
// page's one headline, its chart and its tokens line.
import type * as P from '../../protocol/types';

export type SpendUnit = 'usd' | 'tokens';
export type SpendRange = 'month' | 1 | 30 | 90;
const KEY = 'lumen.spend.unit';

function read(): SpendUnit | null {
  try {
    const v = localStorage.getItem(KEY);
    return v === 'usd' || v === 'tokens' ? v : null;
  } catch {
    return null;
  }
}

export const spendView = $state<{ chosen: SpendUnit | null; range: SpendRange }>({ chosen: read(), range: 'month' });

/** The unit shown: hers, or the month's own (tokens where nothing said money). */
export function unitOf(r: P.SpendReport | null): SpendUnit {
  if (spendView.chosen) return spendView.chosen;
  if (!r) return 'usd';
  const other = r.outside?.on ? r.outside.month.sum : undefined;
  if (r.month.priced || r.month.usd || other?.usd || other?.priced) return 'usd';
  return r.month.replies || other?.replies ? 'tokens' : 'usd';
}

export function chooseUnit(u: SpendUnit) {
  spendView.chosen = u;
  try {
    localStorage.setItem(KEY, u);
  } catch {
    /* kept for this session only */
  }
}

/** The range shown: hers, but 30 days where the engine sends no hours for 24 hours. */
export const rangeOf = (r: P.SpendReport | null): SpendRange => (spendView.range === 1 && !r?.hourly ? 30 : spendView.range);

export const allTokens = (s: P.SpendSum) => s.input + s.output + s.cacheRead + s.cacheWrite;
