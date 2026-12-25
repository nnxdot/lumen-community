// r11-more (acp-agents.png, "a selector like T3 where every ACP agent can be configured easily"): the agents known to
// speak the Agent Client Protocol, each with the command and arguments that start it as an ACP agent and how it is
// installed. From the ACP site's list (agentclientprotocol.com/overview/agents) and each agent's own docs, read on
// 2026-11-28; nothing here is run until she adds one. A command Lumen can install (uv's `uvx`) goes through the
// engine's install flow once added (AGENTS-29); for the rest the picker says how each is installed.
export interface KnownAcp {
  /** The id it is added under (`acp:<id>`). */
  id: string;
  name: string;
  command: string;
  arguments: string[];
  /** How it is installed, in its maker's words; Lumen runs none of these. */
  install: string;
  /** Where the command line comes from. */
  source: string;
}

export const KNOWN_ACP: KnownAcp[] = [
  { id: 'gemini', name: 'Gemini CLI', command: 'gemini', arguments: ['--acp'], install: 'npm install -g @google/gemini-cli', source: 'geminicli.com/docs/cli/acp-mode' },
  { id: 'goose', name: 'Goose', command: 'goose', arguments: ['acp'], install: "Goose's own installer, from block.github.io/goose", source: 'block.github.io/goose/docs/guides/acp-clients' },
  { id: 'qwen', name: 'Qwen Code', command: 'qwen', arguments: ['--acp'], install: 'npm install -g @qwen-code/qwen-code', source: 'github.com/QwenLM/qwen-code, docs/users/integration-zed.md' },
  { id: 'kimi', name: 'Kimi CLI', command: 'uvx', arguments: ['--from', 'kimi-cli', 'kimi', 'acp'], install: 'With uv, which Lumen can install', source: 'github.com/MoonshotAI/kimi-cli' },
  { id: 'auggie', name: 'Augment Code', command: 'auggie', arguments: ['--acp'], install: 'npm install -g @augmentcode/auggie', source: 'docs.augmentcode.com/cli/acp' },
  { id: 'vibe', name: 'Mistral Vibe', command: 'uvx', arguments: ['--from', 'mistral-vibe', 'vibe-acp'], install: 'With uv, which Lumen can install', source: 'github.com/mistralai/mistral-vibe, docs/acp-setup.md' },
  { id: 'copilot', name: 'GitHub Copilot', command: 'copilot', arguments: ['--acp', '--stdio'], install: 'npm install -g @github/copilot', source: 'docs.github.com, Copilot CLI ACP server' },
  { id: 'kiro', name: 'Kiro CLI', command: 'kiro-cli', arguments: ['acp'], install: "Kiro's own installer, from kiro.dev", source: 'kiro.dev/docs/cli/acp' },
  { id: 'openhands', name: 'OpenHands', command: 'openhands', arguments: ['acp'], install: 'uv tool install openhands', source: 'docs.openhands.dev, run-openhands/acp' },
  { id: 'claude-acp', name: 'Claude Agent (ACP adapter)', command: 'claude-agent-acp', arguments: [], install: 'npm install -g @agentclientprotocol/claude-agent-acp', source: 'github.com/zed-industries/claude-agent-acp' },
  { id: 'codex-acp', name: 'Codex (ACP adapter)', command: 'codex-acp', arguments: [], install: 'npm install -g @agentclientprotocol/codex-acp', source: 'github.com/agentclientprotocol/codex-acp' },
];

/** The built-in agents another instance can be made of (an ACP agent is added again as another entry). */
export const INSTANCE_BASES = ['claude', 'codex', 'cursor', 'opencode', 'antigravity', 'muse', 'pi', 'fake'];

/** "Claude Code (2)", "Claude Code (3)", … the first name not taken. */
export function nextName(base: string, taken: string[]): string {
  for (let n = 2; ; n++) {
    const name = `${base} (${n})`;
    if (!taken.includes(name)) return name;
  }
}
