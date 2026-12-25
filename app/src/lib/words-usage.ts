// The usage card's words (POLISH.md 65): in the sidebar, so in the first script. The full view's are in
// words-usage-view.ts, loaded with it.
import type { UsageWindow } from './protocol/types';
import { tidyId } from './model-name';

/** Round 18 (lane picker): a model's window named as every place names the model ("opus" is Opus). */
export const model = (m: string) => tidyId(m);
export const WU = {
  card: 'Usage',
  left: 'left',
  used: 'used',
  /** The card's name for a screen reader and its tooltip: it opens every window. */
  open: 'Usage: every limit each agent reports',
  afterFirstRun: 'not used yet',
  /** Which window the card's figure is: "5 h", "week", "month"; a model's own window by the model alone ("Opus"),
   *  as the card has no room for more beside the agent's name. */
  short: (w: UsageWindow) => (w.model && !w.group ? model(w.model) : w.name === '5h' ? '5 h' : w.name),
  /** r18-agyuse: the card's tip for a group's window: "Claude and GPT models, week". */
  groupTip: (w: UsageWindow) => `${w.group}, ${w.name === '5h' ? '5 hours' : w.name}`,
};
