// Round 26 (lane newthread): New thread's empty page (Sam's 24) and the agent picker's favourites (Sam's 5, 6, 7).
import { n0 } from './words';

export const WNT = {
  // ---------- the empty page ----------
  /** A screen reader's name for what is above the box. */
  before: 'Before you start',
  /** The computer's tile. */
  online: 'Online',
  offline: 'Offline',
  thisComputer: 'This computer',
  working: (n: number) => (n === 0 ? 'Nothing working' : n === 1 ? '1 thread working' : `${n0(n)} threads working`),
  offlineLine: 'It starts when the computer is back',
  computerTip: (name: string) => `Choose where it runs: ${name}`,
  /** The agent's tile. */
  left: (pct: number, window: string) => `${n0(pct)}% left ${window}`,
  window: (name: '5h' | 'week' | 'month') => ({ '5h': 'in 5 hours', week: 'this week', month: 'this month' })[name],
  noLimits: 'No usage limits',
  noLimitsLine: 'It reports no limits, so it runs until you stop it',
  unread: 'Its limits are not read',
  unreadLine: (agent: string) => `Lumen can't read ${agent}'s limits from here`,
  apiKey: 'Pays by use with an API key',
  useOther: (agent: string, pct: number) => `Use ${agent}, ${n0(pct)}% left`,
  agentTip: (name: string) => `Choose the agent and model: ${name}`,
  /** The project's tile. */
  changed: (n: number) => (n === 0 ? 'No changes' : n === 1 ? '1 file changed' : `${n0(n)} files changed`),
  notGit: 'A folder without git',
  noProjectLine: 'It works in a folder of its own, not in a project',
  projectTip: (name: string) => `Choose the project: ${name}`,
  /** Under the tiles. */
  pickUp: 'Pick up',
  lastThread: 'The last thread you had open',
  // ---------- the picker ----------
  favourites: 'Favourites',
  favouritesOf: 'Your favourite models and agents',
  noneHere: 'None of your favourites is on this computer.',
  starModel: (model: string) => `Add ${model} to your favourites`,
  unstarModel: (model: string) => `Take ${model} out of your favourites`,
  starAgent: (agent: string) => `Add ${agent} to your favourites`,
  unstarAgent: (agent: string) => `Take ${agent} out of your favourites`,
  ownModel: (agent: string) => `${agent} picks its own model.`,
  agentsList: 'Agents',
  favAgent: 'Agent',
};
