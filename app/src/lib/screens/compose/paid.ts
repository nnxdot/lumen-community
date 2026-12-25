// r11-more (opencode-models.png, "separate by sub, paid api, and free"): an agent's models under Subscription, Paid
// API and Free. The engine says how each of OpenCode's models is paid for (`Model.paid`); a model it says nothing of
// is its agent's own way: a plan's for Claude Code, Codex, Cursor, Antigravity and Muse, a key's for OpenCode and an
// ACP agent. Within a group, by provider, then by name. Headings only where an agent's models fall in more than one
// group: one group needs none.
import type { Agent, Model, ModelPaid } from '../../protocol/types';

export const PAID_ORDER: ModelPaid[] = ['plan', 'api', 'free'];
export const PAID_WORDS: Record<ModelPaid, string> = { plan: 'Subscription', api: 'Paid API', free: 'Free' };

const base = (id: string) => id.split('~')[0];

export function paidOf(agent: Pick<Agent, 'id'> | undefined, m: Model): ModelPaid {
  if (m.paid) return m.paid;
  const b = agent ? base(agent.id) : '';
  return b === 'opencode' || b.startsWith('acp:') ? 'api' : 'plan';
}

/** The models in their groups, each sorted by provider then name; null where they all fall in one group. */
export function byPaid(agent: Pick<Agent, 'id'> | undefined, models: readonly Model[], always = false): { paid: ModelPaid; models: Model[] }[] | null {
  const groups = new Map<ModelPaid, Model[]>();
  for (const m of models) {
    const p = paidOf(agent, m);
    groups.set(p, [...(groups.get(p) ?? []), m]);
  }
  if (groups.size < 2 && !always) return null;
  const by = (a: Model, b: Model) => (a.provider ?? '').localeCompare(b.provider ?? '', 'en', { sensitivity: 'base' }) || a.name.localeCompare(b.name, 'en', { numeric: true, sensitivity: 'base' });
  return PAID_ORDER.filter((p) => groups.has(p)).map((paid) => ({ paid, models: [...groups.get(paid)!].sort(by) }));
}
