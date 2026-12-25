// The "is writing" pill's words (POLISH.md 71), loaded with the pill. The Effects setting's are in
// screens/settings/words-effects-settings.ts, loaded with Settings.
import type { StepKind } from './protocol/types';

export const WE = {
  // 71: the pill at the top of a working thread.
  /** "Claude Code is writing", or what it is doing when the engine says. */
  doing: (agent: string, kind?: StepKind | 'command') => `${agent} ${DOING[kind ?? 'say'] ?? DOING.say}`,
  pillOpen: (agent: string) => `What ${agent} is doing`,
  pillToEnd: 'Go to the end',
  now: 'Now',
  stop: 'Stop',
  nothingYet: 'Nothing to show yet. The reply is on its way.',
};

const DOING: Record<string, string> = {
  say: 'is writing',
  command: 'is running a command',
  run: 'is running a command',
  read: 'is reading',
  edit: 'is editing',
  write: 'is writing a file',
  search: 'is searching',
  fetch: 'is fetching',
  think: 'is thinking',
  tool: 'is using a tool',
  agent: 'is running a sub-agent',
};
