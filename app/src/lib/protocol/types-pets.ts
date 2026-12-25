// Round 24, lane pets (docs/reports/R24-PETS.md): a pet of her own kept by the engine and shared with every device
// that talks to it, as themes are, and "Draw me a pet": one small request to an agent she picks. The engine's types are
// crates/lumen-proto/src/pets.rs; these must match them exactly. Feature `pets`.
import type { PetFile, PetKept } from '../pets/format';
import type { Id } from './types';

type Empty = Record<string, never>;

export type { PetFile, PetKept };
export interface PetMethods {
  /** Every pet kept here, by name. */
  'pet.list': { params: Empty; reply: { pets: PetKept[] } };
  /** Keeps a pet (a new one, or a new version of one with the same id); refused when it fails the checks. */
  'pet.save': { params: { pet: PetFile }; reply: { pet: PetKept } };
  'pet.delete': { params: { id: string }; reply: Empty };
  /** Asks `agentId` to draw a pet from her words, beside `threadId` (a side request no device is shown, at Plan, with
   *  no tools; removed once it has answered). Replies at once with the request's id; `pet.drawn` brings the answer. */
  'pet.draw': { params: { threadId: Id; agentId: string; model?: string; words: string }; reply: { id: Id } };
}
export interface PetEvents {
  pet: { pet: PetKept };
  'pet.gone': { id: string };
  /** The answer to `pet.draw` (its words, at most 16,000 characters, checked by the device) or why there is none. */
  'pet.drawn': { id: Id; answer?: string; error?: string };
}
