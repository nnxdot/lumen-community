// r17-terms: the words of a guest's comments, a bot channel's claim, the device line and the data notice. An agent's
// plan is its owner's (Antigravity's terms 6(c), and every other agent's personal plan).
export const WT = {
  // A guest (SET.md, "A guest").
  onlyOwner: (owner: string) => `Only ${owner} can send to agents.`,
  commentPh: 'Add a comment…',
  comment: 'Comment',
  commentLabel: 'A comment for the owner',
  commented: "Comment sent. The owner sees it; the agent doesn't.",
  // A comment in the thread.
  fromGuest: (who: string) => `${who} · guest`,
  yourNote: 'Your note',
  commentTag: 'Comment',
  notToAgent: 'Not sent to the agent',
  sendOn: (agent: string) => `Send to ${agent}`,
  sentOn: (agent: string) => `Sent to ${agent}.`,
  // A bot channel's claim (CHANNELS.md).
  claimAsk: (who: string, place: string, bot: string) => `${who} on ${place} wants to be ${bot}'s owner. Is that you?`,
  claimLead: 'Only your own account. Anyone using it can use your agents and their plans.',
  claimYes: "Yes, it's me",
  claimNo: 'No',
  bindOwn: 'Send the code from your own account only. Whoever sends it can use your agents and their plans.',
  // A device approved into her set.
  ownDevices: 'Only your own devices. Anyone using it can use your agents and their plans.',
  // The data notice before an agent's first run on this computer.
  dataHead: (agent: string) => `Before ${agent}'s first run here`,
  dataBody: (agent: string, company: string) =>
    `What you send ${agent}, and what it reads in your project, goes to ${company}. ${company} may record and review it to improve its products, unless you change that in your ${company} settings.`,
  dataOk: 'Send',
  dataCancel: 'Not now',
};

/** The company an agent's runs go to, by the agent's base id. */
export function companyOf(agentId: string): string | null {
  const base = agentId.split('~')[0].replace(/^acp:/, '');
  switch (base) {
    case 'claude':
    case 'claude-api':
      return 'Anthropic';
    case 'codex':
      return 'OpenAI';
    case 'antigravity':
      return 'Google';
    case 'cursor':
      return 'Cursor';
    case 'muse':
      return 'Meta';
    case 'devin':
      return 'Cognition';
    default:
      return null;
  }
}
