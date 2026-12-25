// r16-answer (docs/TURNS.md, "An answer carries the work on"): the words for an answer that went as a message.
export const WA = {
  /** The question had gone as she answered it (its turn was stopped, the engine started again). */
  sentInstead: (agent: string) => `The question had already gone, so your answer went to ${agent} as your message.`,
};
