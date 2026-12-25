// r18-speed: the words of a turn before its first words (screens/StartLine.svelte, the "is writing" pill).
export const WSP = {
  /** Nothing from the agent yet: its program is starting, or it has the message and has said nothing. */
  starting: (agent: string) => `Starting ${agent}…`,
  /** The pill's words then: "Antigravity is starting". */
  pillStarting: (agent: string) => `${agent} is starting`,
  /** The phone's bar under the title then (as its "Writing", "Thinking"). */
  barStarting: 'Starting',
  compacting: 'Compacting…',
  thinking: 'Thinking…',
  /** It has done something the reply's summary doesn't count (a tool of its own), and has nothing running now. */
  working: 'Working…',
};
