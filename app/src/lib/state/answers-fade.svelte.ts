// r17-ask (picture 27): "Answered 'Blue'. Claude Code carries on. Nothing else needs you." stayed on screen until the
// selection moved, even after she switched the thread's agent and asked more. An answer to a question or a request now
// goes a few seconds after it was given: by then the agent carries on, and the conversation shows her answer and what
// the agent does with it. One timer for each answer, none while nothing was answered (idle stays at zero). An answer
// that waits to be sent (offline) and a failure's Try again stay until something else takes them down.
import { SvelteMap } from 'svelte/reactivity';

/** How long an answer stays where the keys were. */
export const ANSWER_STAYS_MS = 6_000;

interface Fades {
  kind: string;
  waits?: boolean;
}

export class AnswerMap<V extends Fades> extends SvelteMap<string, V> {
  // Made at the first answer (a field initialiser would come after the map's own constructor).
  private timers?: Map<string, ReturnType<typeof setTimeout>>;
  override set(key: string, value: V): this {
    super.set(key, value);
    const timers = (this.timers ??= new Map());
    const t = timers.get(key);
    if (t) clearTimeout(t);
    timers.delete(key);
    if (value.kind !== 'failure' && !value.waits) {
      timers.set(
        key,
        setTimeout(() => {
          timers.delete(key);
          if (this.get(key) === value) this.delete(key);
        }, ANSWER_STAYS_MS),
      );
    }
    return this;
  }
  override delete(key: string): boolean {
    const t = this.timers?.get(key);
    if (t) clearTimeout(t);
    this.timers?.delete(key);
    return super.delete(key);
  }
}
