// Round 26, lane composer (Sam's 49: "clicking on a pet should give it animations"): a click or a tap on the pet's
// body plays a short reaction of its own, then it goes back to the thread's mood. Each built-in pet has its own,
// fitted to its art: Mochi, a soft round body, squishes; Byte, a screen, blinks and shakes; Pip, a bird, hops twice;
// Tuft, with its ears, wiggles. A drawn pet hops; a picture's pet plays its own "done" frames as it hops. Through the
// reaction it wears its happy face (the "done" mood's grid or frames), which is the whole reaction while Move is off
// or the system asks for reduced motion: the face changes, nothing moves.
import { isBuiltIn, type BuiltIn, type Mood } from './sprites';

export type Poke = 'squish' | 'blink' | 'hop' | 'wiggle';
const OWN: Record<BuiltIn, Poke> = { mochi: 'squish', byte: 'blink', pip: 'hop', tuft: 'wiggle' };
/** How long a reaction lasts (pets.css times each one to it). */
export const POKE_MS = 700;
/** Byte's blink: its eyes shut for this long at the start. */
export const BLINK_MS = 160;

/** The reaction of the pet chosen (a built-in pet's own, or a hop). */
export function pokeOf(chosen: string): Poke {
  return isBuiltIn(chosen) ? OWN[chosen] : 'hop';
}

/** The face it wears while it reacts: happy, and for a blink its eyes shut first. */
export function pokeMood(p: Poke, sinceMs: number): Mood {
  return p === 'blink' && sinceMs < BLINK_MS ? 'sleep' : 'done';
}
