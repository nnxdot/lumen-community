// The words of what a reply can show (round 9, lane reply): tables, callouts, task lists. The same rules as words.ts:
// plain words, sentence case, whole sentences, no dashes or brackets as punctuation, straight quotes, no emoji. In the
// first script, so small: the words of pictures, math, diagrams and charts are in media/words-media.ts, loaded with them.

/** Code fences drawn as something other than code (Rich.svelte): diagrams, charts and HTML cards. */
export const RICH_LANGS = new Set(['mermaid', 'lumen-visual', 'lumen-chart', 'visual']);

export const WR = {
  table: 'Table',
  done: 'Done',
  notDone: 'Not done',
  footnotes: 'Footnotes',
  footnote: (n: number) => `Footnote ${n}`,
  fnBack: (n: number) => `Back to the text of footnote ${n}`,
  details: 'Details',
  /** A link whose words name another host than the one it goes to. */
  goesTo: (host: string) => `goes to ${host}`,
  callout: { note: 'Note', tip: 'Tip', important: 'Important', warning: 'Warning', caution: 'Caution' } as Record<string, string>,
};
