import { baseModel } from '../daybreak';
import type { Agent, ThreadShell } from '../protocol/types';
import { modelOf } from '../state/lookup';
import schema from './schema.json';

export type Selection = Pick<ThreadShell, 'agentId' | 'model' | 'access'>;
export type Context = typeof empty;
export const empty = { agent: 'none', provider: 'none', model: 'none', access: 'none' };
export type Row = Context & { kind: string; build: number; site: number; count: number };

function known(list: string[], value: string): string {
  return list.includes(value) ? value : 'other';
}

// Only public catalogue entries. Never copy an instance suffix, a bot's name,
// a provider URL or a custom model id into storage or into a report.
export function context(thread?: Selection | null, source?: Agent): Context {
  if (!thread) return empty;
  const agent = known(schema.agent, (source?.base ?? thread.agentId ?? '').split('~')[0].toLowerCase());
  const id = thread.model || source?.defaultModel || '';
  const prefix = id.includes('/') ? id.split('/')[0] : '';
  const inferred = agent === 'codex' ? 'openai' : agent === 'claude' ? 'anthropic'
    : agent === 'gemini' || agent === 'antigravity' ? 'google' : agent === 'cursor' ? 'cursor' : 'unknown';
  const service = (modelOf(source, id)?.provider || prefix || inferred).toLowerCase().replace(/[ _]/g, '-');
  const bare = (agent === 'codex' ? baseModel(id) : id).split('/').at(-1)!.toLowerCase();
  const name = schema.model.includes(bare) ? bare : bare.startsWith('claude-') ? bare.replace(/-\d{8}$|\[1m\]$/, '').replace('.', '-')
    : bare.startsWith('gemini-') ? bare.replace(/-(low|medium|high|xhigh)$/, '') : bare;
  return {
    agent,
    provider: known(schema.provider, service),
    model: known(schema.model, name || 'default'),
    access: known(schema.access, thread.access),
  };
}

export function phoneKind(id: string): string {
  const kind = /^android-(java|native|renderer|panic|anr|memory|resources|start|signal|exit)-/.exec(id)?.[1];
  return kind ?? 'android';
}
