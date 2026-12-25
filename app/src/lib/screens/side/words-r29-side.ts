// Round 29 (lane side, items 137 and 138): the words of side chats with any agent and of past side chats. The same
// rules as words.ts: plain words, sentence case, no dashes, no emoji.
export const WS29 = {
  /** 137: an empty side chat whose agent is not the thread's. */
  emptyOther: (agent: string) => `${agent} reads the thread and answers here. Nothing you ask goes into the thread.`,
  /** 138: the clock key in a side chat's head and its list. */
  recent: 'Recent side chats',
  recentNone: 'No other side chats yet.',
  /** A past side chat in the list, for a screen reader: its first words, its agent and when. */
  recentRow: (words: string, agent: string, when: string) => `${words}, ${agent}, ${when}`,
  /** The new side chat key (it was Start over: the one before is kept now). */
  newChat: 'New side chat',
  newChatTip: 'Start another side chat. This one stays in Recent side chats.',
};
