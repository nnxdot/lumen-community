// r12-settings ("it shows them really ugly like provider/model; it should just show the model name"): how a menu
// names and orders an agent's models. Each model by its own name: the one its agent gives (OpenCode's catalogue has
// them, read by the engine), and only where there is none its id tidied ("claude-haiku-5-5" is "Claude Haiku 5.5").
// Ordered by the model's maker (Anthropic, OpenAI, Google, …, Other) under a quiet heading, inside r11's Subscription,
// Paid API and Free where an agent's models fall in more than one. Where one name comes through two providers, that
// row alone notes its provider. No maker is guessed from anything but the model's own id and name.
import type { Agent, Model, ModelPaid } from './protocol/types';
import { byPaid } from './screens/compose/paid';
import { freeById, modelName } from './model-name';

export { freeById, modelName, tidyId } from './model-name';

/** The makers in the order a menu lists them; anything else is Other, last. */
export const MAKERS = ['Anthropic', 'OpenAI', 'Google', 'DeepSeek', 'Zhipu', 'xAI', 'Qwen', 'Moonshot', 'Mistral', 'Meta', 'MiniMax', 'Amazon', 'Other'] as const;
export type Maker = (typeof MAKERS)[number];
const MAKER_OF: [RegExp, Maker][] = [
  [/claude|anthropic|\bopus\b|\bsonnet\b|\bhaiku\b|\bfable\b/, 'Anthropic'],
  [/gpt|openai|chatgpt|codex|(^|[^a-z])o[1-9](-|$)/, 'OpenAI'],
  [/gemini|gemma|google/, 'Google'],
  [/deepseek/, 'DeepSeek'],
  [/glm|zhipu|z-ai|zai\//, 'Zhipu'],
  [/grok|x-ai|xai\//, 'xAI'],
  [/qwen|alibaba|qwq/, 'Qwen'],
  [/kimi|moonshot/, 'Moonshot'],
  [/mistral|codestral|devstral|magistral|ministral/, 'Mistral'],
  [/llama|meta-|\bmeta\b|\bmuse\b/, 'Meta'],
  [/minimax/, 'MiniMax'],
  [/amazon|\bnova\b/, 'Amazon'],
];

/** Who made it, from its id and name; Other where neither says. */
export function makerOf(m: Model): Maker {
  const s = `${m.id} ${m.name}`.toLowerCase();
  for (const [re, maker] of MAKER_OF) if (re.test(s)) return maker;
  return 'Other';
}

export const isFree = (m: Model) => m.paid === 'free' || freeById(m.id);

/** Where it comes from, for the note on a name two providers offer: the provider's name, else the id's prefix. */
export const providerOf = (m: Model) => m.provider ?? (m.id.includes('/') ? m.id.split('/')[0] : '');

/** The names among these that more than one model carries (so each of those rows notes its provider). */
export function repeated(models: readonly Model[]): Set<string> {
  const seen = new Map<string, number>();
  for (const m of models) {
    const k = modelName(m).toLowerCase();
    seen.set(k, (seen.get(k) ?? 0) + 1);
  }
  return new Set([...seen].filter(([, n]) => n > 1).map(([k]) => k));
}

/** A model as a one-line choice (a Settings select): its name, and its provider only where its name repeats. */
export function modelChoice(m: Model, all: readonly Model[]): string {
  const p = providerOf(m);
  return repeated(all).has(modelName(m).toLowerCase()) && p ? `${modelName(m)} · ${p}` : modelName(m);
}

export type MakerGroup = { maker?: Maker; models: Model[] };
export type ModelSection = { paid?: ModelPaid; groups: MakerGroup[] };

/** These models (of all the agent's `all`) in their sections: by how they are paid for where the agent's fall in more
 *  than one way, then by maker where they come from more than one; the agent's own order where neither applies. */
export function organise(agent: Pick<Agent, 'id'> | undefined, all: readonly Model[], models: readonly Model[]): ModelSection[] {
  const paid = byPaid(agent, all) ? byPaid(agent, models, true) : null;
  const makers = new Set(all.map(makerOf)).size > 1;
  const byName = (a: Model, b: Model) => modelName(a).localeCompare(modelName(b), 'en', { numeric: true, sensitivity: 'base' });
  const split = (ms: readonly Model[]): MakerGroup[] => {
    if (!makers) return [{ models: [...ms] }];
    const g = new Map<Maker, Model[]>();
    for (const m of ms) g.set(makerOf(m), [...(g.get(makerOf(m)) ?? []), m]);
    return MAKERS.filter((k) => g.has(k)).map((maker) => ({ maker, models: g.get(maker)!.sort(byName) }));
  };
  if (paid) return paid.filter((s) => s.models.length).map((s) => ({ paid: s.paid, groups: split(s.models) }));
  return models.length ? [{ groups: split(models) }] : [];
}

/** Find: a model's name, its maker, its provider and its id. */
export function matches(m: Model, q: string): boolean {
  const terms = q.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const hay = `${modelName(m)} ${makerOf(m)} ${providerOf(m)} ${m.id} ${isFree(m) ? 'free' : ''}`.toLowerCase();
  return terms.every((t) => hay.includes(t));
}
