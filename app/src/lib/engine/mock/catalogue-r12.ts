// r12-settings: OpenCode with a full catalogue (`?models=catalogue`), for the model menu's check and pictures: many
// makers, providers that offer the same model, free ones, and a few the catalogue names nothing for (listed by id, so
// the app tidies the id). Made-up names in the shape OpenCode's catalogue gives them. Loaded with the mock only.
import type * as P from '../../protocol/types';
import type { World } from './world';

type Row = [id: string, name: string, provider: string, paid: P.ModelPaid];
const ROWS: Row[] = [
  ['opencode-go/kimi-k3', 'Kimi K3', 'OpenCode Go', 'plan'],
  ['opencode-go/glm-5.3-flash', 'GLM-5.3 Flash', 'OpenCode Go', 'plan'],
  ['opencode-go/deepseek-v4-pro', 'DeepSeek V4 Pro', 'OpenCode Go', 'plan'],
  ['opencode-go/qwen4-coder-plus', 'Qwen4 Coder Plus', 'OpenCode Go', 'plan'],
  ['opencode-go/minimax-m3', 'MiniMax M3', 'OpenCode Go', 'plan'],
  ['opencode-go/hungerg-free', 'HungerG Free', 'OpenCode Go', 'plan'],
  ['zai-coding-plan/glm-5.4', 'GLM-5.4', 'Z.AI Coding Plan', 'plan'],
  ['zai-coding-plan/glm-5.3-flash', 'GLM-5.3 Flash', 'Z.AI Coding Plan', 'plan'],
  ['anthropic/claude-opus-5-5', 'Claude Opus 5.5', 'Anthropic', 'api'],
  ['anthropic/claude-sonnet-5-5', 'Claude Sonnet 5.5', 'Anthropic', 'api'],
  ['anthropic/claude-haiku-5-5', 'Claude Haiku 5.5', 'Anthropic', 'api'],
  ['anthropic/claude-opus-4-8', 'Claude Opus 4.8', 'Anthropic', 'api'],
  ['openai/gpt-6-sol', 'GPT-6 Sol', 'OpenAI', 'api'],
  ['openai/gpt-6-mini', 'GPT-6 mini', 'OpenAI', 'api'],
  ['openai/gpt-5-6-codex', 'GPT-5.6 Codex', 'OpenAI', 'api'],
  ['openai/o7', 'o7', 'OpenAI', 'api'],
  ['google/gemini-4-pro', 'Gemini 4 Pro', 'Google', 'api'],
  ['google/gemini-4-flash', 'Gemini 4 Flash', 'Google', 'api'],
  ['google/gemini-4-flash-lite', 'Gemini 4 Flash Lite', 'Google', 'api'],
  ['deepseek/deepseek-v4-pro', 'DeepSeek V4 Pro', 'DeepSeek', 'api'],
  ['deepseek/deepseek-r3', 'DeepSeek R3', 'DeepSeek', 'api'],
  ['xai/grok-6', 'Grok 6', 'xAI', 'api'],
  ['xai/grok-6-fast', 'Grok 6 Fast', 'xAI', 'api'],
  ['openrouter/kimi-k3', 'Kimi K3', 'OpenRouter', 'api'],
  ['openrouter/qwen4-max', 'Qwen4 Max', 'OpenRouter', 'api'],
  ['openrouter/mistral-large-4', 'Mistral Large 4', 'OpenRouter', 'api'],
  ['openrouter/devstral-3', 'Devstral 3', 'OpenRouter', 'api'],
  ['openrouter/llama-5-405b', 'llama-5-405b', 'OpenRouter', 'api'],
  ['openrouter/nova-pro-2', 'nova-pro-2', 'OpenRouter', 'api'],
  ['openrouter/solar-mini-4.5', 'Solar Mini 4.5 (Preview)', 'OpenRouter', 'api'],
  ['openrouter/daisyrose-27b', 'DaisyRose 27B', 'OpenRouter', 'api'],
  ['moonshot/kimi-k3-thinking', 'Kimi K3 Thinking', 'Moonshot AI', 'api'],
  ['opencode/seaglass-alpha-free', 'Seaglass Alpha Free', 'OpenCode', 'free'],
  ['opencode/tidepool-alpha-free', 'Tidepool Alpha Free', 'OpenCode', 'free'],
  ['opencode/grok-6-fast-free', 'Grok 6 Fast', 'OpenCode', 'free'],
  ['opencode/qwen4-coder-free', 'qwen4-coder-free', 'OpenCode', 'free'],
  ['openrouter/deepseek-v4:free', 'DeepSeek V4', 'OpenRouter', 'free'],
];

export function catalogue(w: World) {
  const oc = w.agents.find((a) => a.id === 'opencode');
  if (!oc) return;
  oc.models = ROWS.map(([id, name, provider, paid]) => ({ id, name, provider, paid, ...(id.startsWith('anthropic/') ? { efforts: ['high', 'max'] } : {}) }));
  oc.defaultModel = 'opencode-go/kimi-k3';
}
