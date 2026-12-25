// Round 26 (lane newthread, Sam's 7: "In new thread, Devin starts out in the Older Models section??"). The picker
// splits an agent's models into its current ones and "Older models" by their names (words-compose `groupModels`: the
// newest version of each family is current). Devin lists SWE-2.1 beside SWE-2 and says SWE-2 (`swe-2-high`) is the
// model it is on, so SWE-2 was read as older, and the picker, which opens where the chosen model is, opened inside
// "Older models". The model the agent itself says it is on is current, whatever its name says.
import { groupModels } from '../words-compose';

export function currentAndOlder<M extends { id: string; name: string }>(models: readonly M[], own?: string): { current: M[]; older: M[] } {
  const g = groupModels(models);
  if (!own || !g.older.some((m) => m.id === own)) return g;
  const current = new Set(g.current);
  return { current: models.filter((m) => m.id === own || current.has(m)), older: g.older.filter((m) => m.id !== own) };
}

/** Round 26 (Sam's 44: "opencode doesnt show whether a model is an OpenRouter model or from another spot"): where an
 *  agent's models come from more than one provider (OpenCode's OpenRouter, OpenCode Zen, a maker's own API…), each row
 *  says its provider; an agent with one provider (or none said) shows nothing more. */
export function manyProviders<M extends { id: string; provider?: string }>(models: readonly M[]): boolean {
  const p = new Set<string>();
  for (const m of models) {
    const v = m.provider ?? (m.id.includes('/') ? m.id.split('/')[0] : '');
    if (v) p.add(v);
    if (p.size > 1) return true;
  }
  return false;
}
