// Round 24, lane pets: the browser stand-in's pet methods (R24-PETS.md). Her pets in memory, and "Draw me a pet"
// answered by a stand-in agent with a fixed drawing after a moment (no agent, no network).
import type * as P from '../../protocol/types';
import { checkPet, type PetKept } from '../../pets/format';
import { builtInGrid, MOODS } from '../../pets/sprites';

type Inside = { emit: (e: string, d: unknown) => void; w: object };
const books = new WeakMap<object, Map<string, PetKept>>();
const bookOf = (w: object) => books.get(w) ?? (books.set(w, new Map()), books.get(w)!);
let n = 0;

/** The stand-in agent's drawing: Mochi's grids in a fox's colours, as an agent would answer, in a code block. */
export function standInAnswer(): string {
  const moods = Object.fromEntries(MOODS.map((m) => [m, builtInGrid('mochi', m)]));
  return 'Here is your pet:\n```json\n' + JSON.stringify({ palette: { a: '#e8894a', s: '#c96d32', c: '#f7d9c4' }, moods }) + '\n```';
}

export async function handle(m: Inside, method: P.Method, p: Record<string, unknown>): Promise<unknown> {
  const b = bookOf(m.w);
  switch (method) {
    case 'pet.list':
      return { pets: [...b.values()].sort((a, c) => a.pet.name.localeCompare(c.pet.name)) };
    case 'pet.save': {
      const why = checkPet(p.pet);
      if (why.length) throw new Error(why.join('; '));
      const k = { pet: p.pet, savedAt: Date.now() } as PetKept;
      b.set(k.pet.id, k);
      m.emit('pet', { pet: k });
      return { pet: k };
    }
    case 'pet.delete':
      b.delete(String(p.id));
      m.emit('pet.gone', { id: String(p.id) });
      return {};
    case 'pet.draw': {
      const id = `pd-${++n}`;
      setTimeout(() => m.emit('pet.drawn', { id, answer: standInAnswer() }), 600);
      return { id };
    }
  }
  throw new Error(`no ${method}`);
}
