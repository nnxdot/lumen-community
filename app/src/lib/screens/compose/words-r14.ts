// Round 14 (lane r14-thread): the message box's floating toolbar, its context ring and a question answered with one
// click. The same rules as words.ts: plain words, sentence case, no dashes or brackets as punctuation, straight quotes.
export const WC14 = {
  /** The floating toolbar on the box's top edge. */
  toolbar: 'Message settings',
  contextUsed: (pct: number) => `${pct}% of the context used`,
  /** The box while a question waits: it is the answer in her own words. */
  ownWords: (agent: string) => `Or tell ${agent} in your own words…`,
  /** Under a question's choices. */
  howClick: (n: number, words: boolean) =>
    `Click a choice${n > 1 && n <= 9 ? `, or press Ctrl+Shift+1–${n}` : n === 1 ? ', or press Ctrl+Shift+1' : ''}.${words ? ' Or answer in your own words below.' : ''}`,
  howTap: (words: boolean) => `Tap a choice.${words ? ' Or answer in your own words below.' : ''}`,
  /** A question that takes words only. */
  wordsBelow: 'Answer in your own words below.',
  /** A question of a card that takes any that apply: the keys pick, then this sends. */
  pickThen: 'Choose any that apply, then send them.',
};
