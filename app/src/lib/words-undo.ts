// Round 9, lane undo: the words of Undo This Turn that the first screen needs (its key, the files' key beside it),
// the words a restart leaves in a thread (PROTOCOL-2.md, "Agents that outlive a restart") and Keep Awake's row. The
// ask's, the thread's line and the branch's line are in `undo/words-ask.ts`, loaded with them.
export const WUN = {
  undoTurn: 'Undo this turn',
  // A phone's row of words under a message, where room is short.
  undoTurnRow: 'Undo turn',
  // Undo to here, beside Undo this turn: what it is.
  undoToTip: 'Undo to here: the files only',
  working: 'Undo once the agent stops.',
  undoneNote: (title?: string) => (title ? `You undid a turn. It is kept on "${title}".` : 'You undid a turn. It is kept on a branch of its own.'),
  // engine-restarted, by why (PROTOCOL-2.md)
  restarted: (detail: string | undefined, agent: string) =>
    ({
      'carried-on': `Lumen restarted, and ${agent} carried on. It can't use Lumen's own tools until your next message.`,
      gone: `Lumen restarted. ${agent} had already stopped, so the reply before this was cut short. The computer may have stopped too.`,
      inside: 'Lumen restarted. The demo agent runs inside Lumen, so the reply before this stopped with it.',
      'not-kept': `Lumen restarted. On this computer an agent cannot carry on through a restart yet, so ${agent}'s reply before this was cut short.`,
      secret: `Lumen restarted. You gave ${agent} a secret in this turn, and Lumen keeps no secret through a restart, so it can't hide that one in what comes next. Lumen stopped ${agent}. Send the message again to go on.`,
    })[detail ?? ''] ?? 'The engine restarted, so the reply before this was cut short.',
  // Settings → General → This computer
  keepAwake: 'Keep awake while agents work',
  keepAwakeHelp: "This computer doesn't sleep while an agent works or waits for you. The screen can still turn off.",
};
