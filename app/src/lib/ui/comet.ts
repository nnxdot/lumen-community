// The agent comet (round 14, lane solar; Sam, 2026-11-30: "do the comet", concept 2 of lumen-next-drawings/r14-no-oil):
// the sign that an agent is writing now, in place of the oil. Each agent has its colour (--color-ag-*, dark.css and
// tools/dark.mjs, a mark at 3:1 on every ground); a bot's is the bots' violet.
const KEYS: Record<string, string> = {
  claude: 'claude', 'claude code': 'claude', 'claude-acp': 'claude',
  codex: 'codex', 'codex-acp': 'codex',
  opencode: 'opencode', cursor: 'cursor', antigravity: 'antigravity', muse: 'muse', devin: 'devin', pi: 'pi',
};
/** The CSS colour of an agent's comet: its own, a bot's violet, or the working teal for any other. */
export function cometColour(agentId: string | undefined, bot = false): string {
  if (bot) return 'var(--color-bot)';
  const k = KEYS[(agentId ?? '').split('~')[0].replace(/^acp:/, '').toLowerCase()];
  return `var(--color-ag-${k ?? 'other'})`;
}
