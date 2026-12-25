// r24-steer: a message while the agent's helpers work (its sub-agents, commands it left running, watches, helpers Lumen
// started for it). It always reaches the main agent; the helpers keep working.

export const WS24 = {
  /** The line under the box on a computer (short: it shares one line with the keys), where the agent can be told while
   *  it works. Her message then shows "Waits for … to read it", then "Steered in". */
  toAgentNow: (_agent: string) => 'Goes in now · helpers work on',
  /** The same for an agent that can't be told while it works (Cursor, Antigravity, Muse, Devin, ACP agents): its queued
   *  bubble says it waits for the reply's end. */
  queuedHelpers: (_agent: string) => 'Queued · helpers work on',
};
