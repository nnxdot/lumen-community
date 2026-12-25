// AGENTS-A.md: what the UI reads of an agent's models and levels for Cursor and OpenCode (and any agent like them).
// The words follow words.ts's rules: plain words, sentence case, whole sentences.
import type { Access, Agent, Model } from './protocol/types';
import { accessName } from './words';
import { modelChoice, modelName } from './models-r12';

export const WA = {
  unasked: (name: string) => `${name} runs commands without asking at this level.`,
  unknown: (name: string) => `Lumen cannot tell whether ${name} asks before commands at this level.`,
  unaskedAt: (name: string, levels: string) => `${name} runs commands without asking at ${levels}.`,
};

/** A model's effort levels: its own where the engine gives them (OpenCode's variants; [] says none), else the agent's. */
export function effortsOf(agent: Agent | undefined, modelId?: string): string[] {
  const m = modelId ? agent?.models.find((x) => x.id === modelId) : undefined;
  return m?.efforts ?? agent?.efforts ?? [];
}

/** A model as a menu names it: its own name only (r12-settings, models-r12.ts); given the agent's models, with its
 *  provider where two providers offer that name. */
export const modelLabel = (m: Model, all?: readonly Model[]) => (all ? modelChoice(m, all) : modelName(m));

/** The note beside an access level, when the agent cannot be held to it: it runs commands unasked below Full access. */
export function heldNote(agent: Agent | undefined, access: Access | undefined): string | undefined {
  if (!agent || !access || access === 'fullAccess') return undefined;
  const k = agent.access?.[access];
  return k === 'unasked' ? WA.unasked(agent.name) : k === 'unknown' ? WA.unknown(agent.name) : undefined;
}

/** For an agent's card: every level below Full access at which it runs commands unasked, in words. */
export function unaskedLevels(agent: Agent): string | undefined {
  const levels = (['plan', 'acceptEdits', 'auto'] as const).filter((a) => agent.access?.[a] === 'unasked').map(accessName);
  if (!levels.length) return undefined;
  const list = levels.length === 1 ? levels[0] : `${levels.slice(0, -1).join(', ')} and ${levels[levels.length - 1]}`;
  return WA.unaskedAt(agent.name, list);
}
