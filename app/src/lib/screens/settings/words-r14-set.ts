// Round 14, lane desk (docs/reports/R14-DESK.md, Sam's 7): what an agent starts on when Lumen picks nothing for it.
// "Its own: Opus 5.5" read like a fault; the key now names the model, and the effort key says "Default effort".
export const W14S = {
  /** The model key when nothing is chosen and the agent says what it starts on: just that model. */
  defaultModel: 'Default model',
  /** The first line of the model menu: the agent's own default, with the model under it when it says one. */
  byDefault: 'Default',
  defaultEffort: 'Default effort',
  defaultShort: 'Default',
  /** Round 17: Settings, General, the line under each reply (SpentRow.svelte). */
  spent: {
    head: 'Replies',
    title: 'Show what each reply used',
    help: 'The tokens and cost under each reply, as its agent reported them. The Spending and Usage pages keep theirs. Kept on this device.',
  },
};

// Round 14 (Sam's 32): a project with no picture wears a mark on its colour, not its first letter.
export const W14P = {
  iconMark: 'Its mark, on the colour below',
  iconNone: 'None found in the folder, so its mark',
  iconUseMark: 'Use its mark',
};
