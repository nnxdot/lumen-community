// Round 25 (lane draft): New thread as a thread, and a draft in the lists.
export const WDR = {
  /** The lists' group above the threads. */
  drafts: 'Drafts',
  /** The row's mark and the thread bar's label. */
  draft: 'Draft',
  /** A draft's row on its way to being a thread. */
  starting: 'Starting',
  /** A draft with only files in it. */
  filesOnly: (n: number) => (n === 1 ? '1 file' : `${n} files`),
  /** A screen reader's name for a draft's row. */
  rowLabel: (title: string) => `Draft: ${title}`,
  /** The keys under the box. */
  newLine: 'new line',
};
