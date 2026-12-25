// Round 24, lane pets: the runtime checks of the pet methods and events. Not in the first script: the tests merge them
// over schema.ts's METHODS and EVENTS. A pet itself is checked in full by pets/format.ts `checkPet`.
import type * as P from './types';
import { arr, id, int, lit, num, obj, opt, rec, str, type Check } from './schema';
import { MOODS } from '../pets/sprites';

const empty = obj({});
const PetFile = obj({
  format: lit('lumen-pet/1'),
  id: str,
  name: str,
  by: lit('person', 'agent'),
  palette: opt(obj({ a: str, s: str, c: str })),
  moods: opt(rec(MOODS, arr(str))),
  sheet: opt(obj({ png: str, frameW: int, frameH: int, frames: arr(int) })),
});
const any = PetFile as Check<unknown>;
const kept = obj({ pet: PetFile, savedAt: num });

export const PET_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'pet.list': { params: empty, reply: obj({ pets: arr(kept) }) },
  'pet.save': { params: obj({ pet: any }), reply: obj({ pet: kept }) },
  'pet.delete': { params: obj({ id: str }), reply: empty },
  'pet.draw': { params: obj({ threadId: id, agentId: str, model: opt(str), words: str }), reply: obj({ id }) },
};
export const PET_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  pet: obj({ pet: kept }),
  'pet.gone': obj({ id: str }),
  'pet.drawn': obj({ id, answer: opt(str), error: opt(str) }),
};
