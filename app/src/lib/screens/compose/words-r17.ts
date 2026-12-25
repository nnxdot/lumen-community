// Round 17 (lane compose): the words this lane adds to the message box's one key and its menu.
export const WR17 = {
  /** The menu's effort part, where the chosen model lists no levels (Sam's 03, 11). */
  noLevels: (model: string) => `${model} has no effort levels`,
  /** Where the agent has no effort setting at all. */
  noEffortSetting: (agent: string) => `${agent} has no effort setting`,
  /** The thinking step's key, open and shut, for a screen reader. */
  showThinking: 'Show the whole thinking',
  hideThinking: 'Hide the thinking',
  /** The dev server note at a thread's end, when its server no longer answers. */
  stopped: 'Stopped',
};
