// Round 15 (lane keys): the words of the message box's effort key and its menu.
export const WK = {
  /** The menu's heading: whose levels these are. */
  effortFor: (model: string) => `Effort for ${model}`,
  /** The key's name for a screen reader and its tooltip. */
  effortKey: (level: string) => `Effort: ${level}`,
  /** The key's word while no level is chosen: the agent's own. */
  byDefault: 'Default',
  /** The tooltip's word while no level is chosen. */
  defaultTip: "Effort: the agent's own default",
};
