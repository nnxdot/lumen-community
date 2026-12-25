// r16-devin: the words of an agent that isn't installed (AgentMissing.svelte, AgentState.svelte's tip), and of an
// agent's environment line that could not be read (AgentEnvPart.svelte). Sam: "Devin is broken it just says Not found
// and no other info".

/** One line of what each agent is, from its own pages. */
const ABOUT: Record<string, string> = {
  claude: "Anthropic's coding agent.",
  codex: "OpenAI's coding agent.",
  cursor: "Cursor's coding agent, without the editor.",
  opencode: 'An open-source coding agent that works with many model providers.',
  antigravity: "Google's coding agent.",
  muse: "Meta's coding agent.",
  devin: "Cognition's coding agent. Lumen runs it through ACP.",
  pi: 'A small coding agent that works with many model providers.',
};

/** Its own pages, as the engine gives them (`setup/plans.rs` `site`), for an engine that sends no plan. */
export const SITES: Record<string, string> = {
  claude: 'https://code.claude.com/docs',
  codex: 'https://developers.openai.com/codex',
  cursor: 'https://cursor.com/cli',
  opencode: 'https://opencode.ai',
  antigravity: 'https://antigravity.google',
  muse: 'https://dev.meta.ai',
  devin: 'https://docs.devin.ai/cli',
  pi: 'https://pi.dev',
};

const list = (xs: string[]) => (xs.length < 2 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`);
const SHOWN = 6;

export const WM = {
  chip: 'Not installed',
  notOn: (computer: string) => (computer ? `Not installed on ${computer}.` : 'Not installed on this computer.'),
  about: (base: string, acp: boolean) => ABOUT[base] ?? (acp ? 'An agent Lumen runs through ACP, the Agent Client Protocol.' : ''),
  learnMore: 'Learn more',
  learnMoreAbout: (name: string) => `Learn more about ${name}`,
  install: 'Install…',
  howInstall: 'How to install',
  installAbout: (name: string) => `Install ${name}`,
  /** Where Lumen looked, as the chip's tip and a phone's quiet line. */
  looked: (names: string[], dirs: string[], computer: string): string => {
    const what = names.length ? list(names) : 'it';
    if (!dirs.length) return `Lumen looked for ${what} on ${computer || 'this computer'}'s search path and where installers put agents.`;
    if (dirs.length === 1) return `Lumen looked for ${what} at ${dirs[0]}.`;
    const shown = dirs.slice(0, SHOWN);
    const more = dirs.length - shown.length;
    return `Lumen looked for ${what} in ${shown.join(', ')}${more ? ` and ${more} more folder${more === 1 ? '' : 's'}` : ''}.`;
  },
  lookedAll: (names: string[], dirs: string[]) => `Lumen looked for ${names.length ? list(names) : 'it'} in: ${dirs.join(', ')}.`,
  throughAcp: 'Through ACP',
  throughAcpTip: (name: string) => `Lumen runs ${name} through the Agent Client Protocol (ACP).`,

  envFailed: "Couldn't read its environment values",
  envTryAgain: 'Try again',
  envReading: 'Reading…',
};
