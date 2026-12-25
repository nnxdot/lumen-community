// r27-steer (Sam's 97 and 98): the words of steering every agent, and of an agent steering its helpers.
export const WS27 = {
  /** Toast: her words went into a reply whose agent can't take words mid-way: it ended there and goes on with them. */
  goesOn: (agent: string) => `Sent. ${agent} goes on with it now.`,
  /** Toast and quiet line: the agent can't be steered yet (no session to carry on), so it waits for the reply's end. */
  cantYet: (agent: string) => `${agent} can't be steered yet, so it reads this when the reply ends.`,
  /** 98: a quiet line under a helper, for words its main agent told it while it worked (`steer_helper`). */
  told: (helper: string) => `Told ${helper}:`,
  /** 98: its label for a screen reader. */
  toldName: (helper: string, words: string) => `Told ${helper}: ${words}`,
  /** 98: while the helper has not read them yet. */
  toldUnread: 'not read yet',
};
