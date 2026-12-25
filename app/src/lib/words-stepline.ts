// r17-subagents: the words of a step's line (screens/steps/stepline.ts) and of a sub-agent's totals.
import { n0 } from './words';

const plural = (n: number, one: string, many: string) => `${n0(n)} ${n === 1 ? one : many}`;

export const WSL = {
  failed: 'failed',
  lookingUp: 'Looking up tools',
  lookedUp: 'Looked up tools',
  messaging: 'Messaging',
  messaged: 'Messaged',
  aHelper: 'a helper',
  checking: 'Checking on a helper',
  checked: 'Checked on a helper',
  stopping: 'Stopping a helper',
  stoppedOne: 'Stopped a helper',
  aTool: 'A tool',
  /** "· tried 5 times, failed", "· 3 times". */
  times: (n: number, failed: boolean) => (failed ? `· tried ${n0(n)} times, failed` : `· ${n0(n)} times`),
  /** A failed step's reason opened in full, and closed. */
  showWhy: (what: string) => `Show why ${what} failed`,
  hideWhy: (what: string) => `Hide why ${what} failed`,
  tokens: (n: number) => plural(n, 'token', 'tokens'),
  toolUses: (n: number) => plural(n, 'tool use', 'tool uses'),
  usedTools: (names: string) => `used ${names}`,
  usage: 'What it used',
};
