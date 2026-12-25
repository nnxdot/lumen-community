// Round 16, lane projicon (docs/reports/R16-PROJICON.md): a project's colour, picture, mark or look in the folder that
// did not go through, said in words beside its mark and in its popover, with Try again.
export const WPA = {
  colour: "The colour wasn't changed.",
  picture: "The picture wasn't set.",
  mark: "The mark wasn't set.",
  look: "The folder wasn't looked in again.",
  /** While the engine has not answered for a moment. */
  waiting: (who: string) => `Waiting for ${who} to answer…`,
  /** No answer at all within the wait. */
  noAnswer: (who: string, s: number) => `${who[0].toUpperCase()}${who.slice(1)} didn't answer in ${s} seconds.`,
  notConnected: (who: string) => `Lumen isn't connected to ${who}.`,
  gone: 'That project is no longer on the list.',
  failed: 'That did not go through.',
  /** Who answers: on a computer its own engine, on a phone the computer it steers. */
  engine: "Lumen's engine",
  tryAgain: 'Try again',
  dismiss: (name: string) => `Dismiss the note on ${name}`,
};
