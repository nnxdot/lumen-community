// r16-answer (docs/TURNS.md, "An answer carries the work on"): a question that had gone as she answered it (its turn
// was stopped, the engine started again) never takes her answer with it: the answer goes to the agent as her message,
// which starts its next turn, or waits behind the one working now.
import { EngineError } from '../protocol/types';
import type { App } from './app.svelte';
import { WA } from '../words-answer';

/** The engine's word that what she answered no longer waits. */
export const gone = (e: unknown) => e instanceof EngineError && e.code === 'conflict';

/** Her answer as her message in thread `id`; what the thread says after it, or null when it could not be sent. */
export async function asMessage(app: App, id: string, words: string): Promise<string | null> {
  const text = words.trim();
  const s = app.shells.get(id);
  if (!text || !s) return null;
  try {
    await app.out('thread.send', { id, text }, id, text);
  } catch (e) {
    app.fail(e);
    return null;
  }
  const said = WA.sentInstead(app.agentName(s.agentId));
  app.say(said);
  return said;
}
