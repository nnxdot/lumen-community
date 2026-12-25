// r17-steer: a message sent while an agent works. Plain Send queues it; Send now and the steer key (⌘↵ on a Mac,
// Ctrl ↵ elsewhere) send it into the working reply, and such a message is marked where it went in.

const hm = (t: number) => new Date(t).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });

export const WST = {
  /** The line under a working thread's box, where its agent can be told now. */
  queuedOrNow: (mac: boolean) => `Queued · ${mac ? '⌘↵' : 'Ctrl ↵'} sends it now`,
  /** The mark under a message the working agent took into its reply. */
  steered: 'Steered in',
  steeredTip: (agent: string, at: number) => `Sent into ${agent}'s working reply. ${agent} took it at ${hm(at)}.`,
  steeredLabel: (agent: string, at: number) => `Steered in: ${agent} took it at ${hm(at)}`,
  /** In its input, not read yet: Claude Code in a tool call of its own (a sub-agent's) reads it at the call's end;
   *  r24-steer: sent before it began, or beside its helpers, at its next step. */
  unread: (agent: string) => `Waits for ${agent} to read it`,
  unreadTip: (agent: string) => `Sent into ${agent}'s working reply. ${agent} reads it at its next step; nothing is stopped.`,
  /** The line under the box while the turn only waits on its own sub-agents: a message goes to the agent now. */
  toAgentNow: (agent: string) => `Goes to ${agent} now`,
};
