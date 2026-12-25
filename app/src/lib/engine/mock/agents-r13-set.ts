// r13-agents (`?data=agents`): the demo with Devin and Pi as the engine lists them (agents/devin.rs, agents/pi.rs),
// Codex signed in with a key from this computer's environment, and Pi with its own values (a key kept as a secret and
// a proxy), for Settings → Agents' checks and pictures. Loaded with the data sets only.
import type * as P from '../../protocol/types';
import { demo } from './demo';
import { agent, type World } from './world';
import { seed } from './agent-env';

const PI_NOTES: P.AccessNotes = {
  plan: 'Pi has no plan mode: here it is given only its tools that read, so it reads, searches and answers.',
  acceptEdits: "Pi can't ask you while it works, so at this level it is given no shell: it reads, edits files and answers.",
  auto: 'Pi never asks before it runs a command and has no judge of its own: here it runs commands without asking, as at Full access.',
};
const DEVIN_NOTES: P.AccessNotes = {
  auto: "Devin's Smart mode: a fast model of Devin's decides which commands are safe to run, and asks you about the rest. Where your organisation turns Smart off, it asks about every command.",
};

export function agentsWorld(now: number): World {
  const w = demo(now);
  const at = w.agents.findIndex((a) => a.id === 'antigravity');
  // r17-agents: Pi, then Devin first of the ACP agents (agents/mod.rs); Devin's thinking levels as its session lists
  // them (Adaptive has none), and pictures for Pi.
  const devin = agent('devin', 'Devin', 'DV', [], {
    version: '3000.15.14',
    models: [
      { id: 'adaptive', name: 'Adaptive', efforts: [] },
      { id: 'claude-opus-5-5-medium', name: 'Claude Opus 5.5' },
      { id: 'swe-2-high', name: 'SWE-2' },
    ],
    efforts: ['low', 'medium', 'high', 'xhigh', 'max'],
    defaultModel: 'swe-2-high',
    access: { plan: 'asks', acceptEdits: 'asks', auto: 'reviewed', fullAccess: 'unasked' },
    accessNotes: DEVIN_NOTES,
    can: ['files', 'plan', 'effort'],
  });
  w.agents.splice(
    at,
    0,
    agent('pi', 'Pi', 'PI', [], {
      version: '0.71.0',
      models: [
        { id: 'openrouter/kimi-k3', name: 'Kimi K3', provider: 'OpenRouter', paid: 'api' },
        { id: 'openrouter/deepseek-v4-pro', name: 'DeepSeek V4 Pro', provider: 'OpenRouter', paid: 'api' },
        { id: 'ollama/llama4', name: 'llama4', provider: 'Ollama', efforts: [] },
      ],
      efforts: ['off', 'minimal', 'low', 'medium', 'high', 'xhigh'],
      access: { plan: 'asks', acceptEdits: 'asks', auto: 'unasked', fullAccess: 'unasked' },
      accessNotes: PI_NOTES,
      can: ['steer', 'images', 'files', 'fork', 'effort'],
      problem: 'not-signed-in',
      signIn: 'pi auth login',
    }),
  );
  // After every built-in agent (the demo lists Antigravity last).
  w.agents.push(devin);
  const codex = w.agents.find((a) => a.id === 'codex')!;
  codex.apiKey = { name: 'OPENAI_API_KEY' };
  delete codex.plan;
  w.usage.push({ agentId: 'devin', readable: false, windows: [] }, { agentId: 'pi', readable: false, windows: [] });
  seed(w, 'pi', [
    { key: 'OPENROUTER_API_KEY', secret: true, set: true },
    { key: 'HTTPS_PROXY', value: 'http://proxy.studio.lan:3128' },
  ]);
  return w;
}
