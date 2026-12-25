// Settings' words for what an agent can and cannot do through Lumen (docs/AGENTS-B.md). Loads with Settings.
import type { AgentAbility } from './protocol/types';

const ABILITY: Record<AgentAbility, string> = {
  steer: 'telling it something while it works',
  images: 'pictures as pictures',
  files: 'attached files',
  fork: 'forking its own session',
  effort: 'an effort level',
  plan: 'a plan as it goes',
  commands: 'its own slash commands',
  tools: "Lumen's tools in a bot's job",
};
/** What Settings lists as missing, in this order. */
const LACKS: AgentAbility[] = ['steer', 'images', 'fork', 'files', 'effort'];

export const WA = {
  atLevels: 'At these levels',
  notThrough: 'Not through Lumen',
  lacks: (can: AgentAbility[]) => {
    const missing = LACKS.filter((a) => !can.includes(a)).map((a) => ABILITY[a]);
    return missing.length ? missing.join(', ').replace(/^./, (c) => c.toUpperCase()) + '.' : '';
  },
};
