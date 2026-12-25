// Round 9, lane undo: Undo This Turn's ask, the toast after it, the thread's line and the branch's own line. The
// current Lumen's words where it has them (Messages.kt `undoTurnOffer`). Loaded with the pieces that show them.
const plural = (n: number, one: string, many: string) => `${n.toLocaleString('en')} ${n === 1 ? one : many}`;

export const WUA = {
  askTitle: 'Undo this turn?',
  key: 'Undo turn',
  goes: 'Goes',
  stays: 'Stays',
  filesGo: 'Every change to the files since just before this turn, made by it or after it.',
  filesElsewhere: "The files as they are, because this turn's checkpoint was taken in another checkout.",
  filesNone: 'The files as they are, because this turn has no checkpoint to go back to.',
  turnsGo: (later: number, agent: string) =>
    (later === 0 ? 'This turn' : later === 1 ? 'This turn and the one after it' : `This turn and the ${later} after it`) +
    `, from the conversation and from what ${agent} remembers.`,
  kept: 'Every message, on a branch beside this thread, as it is now.',
  prompt: 'Its prompt, back in the message box if that is empty.',
  // The toast: short, since the thread's own line says where the turns are kept.
  done: (turns: number, files: 'restored' | 'none' | 'elsewhere') =>
    (turns === 1 ? 'Turn undone' : `${plural(turns, 'turn', 'turns')} undone`) +
    (files === 'restored' ? ', files and all.' : files === 'elsewhere' ? '. The files stay, because they were kept in another checkout.' : '.'),
  openBranch: 'Open it',
  openThread: 'Open that thread',
  filesBack: 'Bring its file changes back',
  // A branch's own line, at its top.
  branchNote: (from: string | undefined, on: string) => `${from ? `Kept from "${from}"` : 'Kept'} when a turn was undone. Lumen archives it on ${on} and never deletes it.`,
};
