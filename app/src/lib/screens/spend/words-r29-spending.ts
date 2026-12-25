import { plural } from '../../words';

const list = (xs: string[]) => (xs.length > 1 ? `${xs.slice(0, -1).join(', ')} and ${xs.at(-1)}` : (xs[0] ?? ''));

export const WR29 = {
  counts: (replies: number, messages: number) => replies + messages ? plural(replies + messages, "reply", "replies") : "",
  missing: 'Lumen totals are unavailable for this range.',
  partial: 'Dollar amounts exclude usage without a price.',
  onlyTokens: 'No price available. Showing tokens.',
  subtotal: 'All Lumen models',
  grouped: 'Lumen reports individual models for the month only.',
  reading: 'Reading the agents’ histories.',
  head: 'Use outside Lumen',
  switchOn: 'Count agent use outside Lumen',
  switchText: 'Include Claude Code, Codex, Pi and OpenCode usage from linked computers. Lumen shares usage totals with your linked computers. Agent histories stay on each computer. Budgets still apply to local Lumen usage.',
  found: (parts: string[]) => (parts.length ? `Found ${list(parts)}.` : 'No agent histories found on this computer yet.'),
  foundOne: (name: string, files: number) => `${name} (${plural(files, 'file', 'files')})`,
  readAt: (when: string) => `Last read ${when}.`,
};
