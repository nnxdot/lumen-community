// Round 28 (lane health, Sam's 120: "it crashes when it pings offline devices … it shouldnt crash when sth is
// offline"). Another computer of the set that can't be reached is a normal state, not a fault of this app: the
// engine refuses what would go there with its own words (crates/lumen-engine/src/set/door.rs `cannot_reach`, and
// set/link.rs `call` when no answer came), the device shows as offline where devices show, and a refusal of that kind
// that no screen caught is never filed in Health as "This app" (screens/settings/health-start.svelte.ts).
import { EngineError } from '../protocol/types';

/** The engine's words for a computer of the set it could not reach (and a cloud provider's, cloud/providers.rs). */
const FAR = /can.t be reached now|did not answer in time; it may have been done there|link to that computer dropped before it answered/i;

/** Is this the engine saying another computer can't be reached now? */
export function isFarRefusal(e: unknown): boolean {
  return e instanceof EngineError && e.code === 'unavailable' && FAR.test(e.message);
}

/** Words kept in a crash record (scrubbed, one line) that are a far computer's refusal: such a record was never a
 *  crash, and builds before round 28 kept them. */
export function farWords(words: string | undefined): boolean {
  return !!words && /can.t be reached now/i.test(words) && /Nothing was sent to it/i.test(words);
}
