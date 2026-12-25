// Round 24, lane pets: "Each agent brings its own pet": the pet's body in its agent's colour (the theme's `ag-<agent>`
// tokens, THEMES.md "Agent marks"), its shade that colour deepened with the theme's shade. An instance (`claude~work`)
// takes its agent's colour; an agent with no token of its own, `ag-other`.
// Hook for lane usage's lib/agent-colour.ts: where it is merged, `agentInk` may take its token from there instead.
const OWN = new Set(['claude', 'codex', 'cursor', 'opencode', 'antigravity', 'muse', 'pi', 'devin']);

export function agentToken(agentId: string | undefined): string {
  const base = (agentId ?? '').split('~')[0];
  return OWN.has(base) ? `ag-${base}` : 'ag-other';
}

export function agentInk(agentId: string | undefined): { a: string; s: string } {
  const t = agentToken(agentId);
  return { a: `var(--color-${t})`, s: `color-mix(in srgb, var(--color-${t}) 78%, var(--color-shade))` };
}
