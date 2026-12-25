// Round 18 (lane sheet, polish ideas 7 and 8): the words this lane adds to the model menu.
export const WSH = {
  /** The effort row's first segment: the model's own effort, no level chosen. */
  auto: 'Auto',
  /** Its tip and its words for a screen reader. */
  autoTip: "The model's own effort",
  /** A row's quiet word: its maker, and "default" beside it on the agent's own. */
  makerWord: (maker: string | undefined, isDefault: string | false) => [maker, isDefault].filter(Boolean).join(' · '),
};
