// r29-spending (Sam's 132, "general agent use as part of the token and money costs"): what the agents used outside
// Lumen, read by the engine from their own histories on its computer (Claude Code, Codex, Pi, OpenCode), beside what
// Lumen's own replies used. The engine's types are crates/lumen-proto/src/spend_outside.rs; these match them exactly.
// `usd` is what a history wrote its messages cost; `worked` what the rest would cost at list prices, never what was
// paid (a subscription pays by the month); `unpriced` the messages with neither, counted in tokens only.
import type { SpendDaily, SpendHourly, SpendSum, Time } from './types';

export interface OutsideSum extends SpendSum {
  worked: number;
  unpriced: number;
}
/** An agent (`claude`, `codex`, `pi`, `opencode`) or a model, as its history named it (`""` for none). */
export interface OutsideRow extends OutsideSum {
  key: string;
}
/** One of the page's ranges: its sum and its rows by agent and model, costliest first. */
export interface OutsideRange {
  sum: OutsideSum;
  agents: OutsideRow[];
  models: OutsideRow[];
}
/** An agent whose history was found: how many files were read, and whether they write money. */
export interface OutsideSource {
  agent: string;
  files: number;
  money: boolean;
}
/** `SpendReport.outside`: absent from an engine before it. */
export interface SpendOutside {
  /** Settings → Spending's switch; off: nothing is read and the rest is empty. */
  on: boolean;
  /** A read is going; what shows is the last one's (a `spend` event follows when it found something new). */
  reading?: boolean;
  readAt?: Time;
  sources: OutsideSource[];
  month: OutsideRange;
  day: OutsideRange;
  days30: OutsideRange;
  days90: OutsideRange;
  /** By agent; a series' `usd` is written and worked-out dollars together. */
  daily: SpendDaily;
  hourly: SpendHourly;
}
export interface SpendOutsideMethods {
  /** Settings → Spending's switch for the use outside Lumen (kept by the engine). */
  'spend.outside': { params: { on: boolean }; reply: { on: boolean } };
}
