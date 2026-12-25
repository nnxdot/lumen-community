// r13-agents (AGENTSETUP.md, "An agent's own environment values"): agent.env and agent.envSet in the MockEngine, as
// lumen-engine answers them (crates/lumen-engine/src/agent_env.rs): names checked, a secret's value never sent back,
// and an agent whose API key is among its values signed in with it (`Agent.apiKey`). Loaded the first time one is
// called. `?keystore=none` stands for a computer with no keystore (its secrets in the engine's own file).
import type * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { World } from './world';

interface Inside {
  w: World;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
}

type Inner = World & { agentEnv?: Record<string, P.AgentEnvValue[]>; agentSecrets?: Record<string, string> };

/** Each agent's API key variables, as the engine's `key_vars`. */
const PROVIDERS = ['ANTHROPIC_API_KEY', 'OPENAI_API_KEY', 'GEMINI_API_KEY', 'OPENROUTER_API_KEY', 'OPENCODE_API_KEY', 'DEEPSEEK_API_KEY', 'MISTRAL_API_KEY', 'GROQ_API_KEY', 'XAI_API_KEY'];
export const KEY_VARS: Record<string, string[]> = {
  claude: ['ANTHROPIC_API_KEY', 'ANTHROPIC_AUTH_TOKEN'],
  codex: ['OPENAI_API_KEY', 'CODEX_API_KEY'],
  cursor: ['CURSOR_API_KEY'],
  muse: ['META_API_KEY'],
  devin: ['WINDSURF_API_KEY'],
  opencode: PROVIDERS,
  pi: PROVIDERS,
};

const store = (): 'keystore' | 'file' => (typeof location !== 'undefined' && new URLSearchParams(location.search).get('keystore') === 'none' ? 'file' : 'keystore');
const good = (k: string) => /^[A-Za-z_][A-Za-z0-9_]{0,119}$/.test(k) && !k.toUpperCase().startsWith('LUMEN_');

/** The key an agent is signed in with, from its own values. */
export function keyOf(id: string, own: P.AgentEnvValue[]): P.AgentKey | undefined {
  const vars = KEY_VARS[id.split('~')[0]] ?? [];
  const v = vars.map((k) => own.find((x) => x.key === k && (x.secret ? x.set : !!x.value?.trim()))).find(Boolean);
  return v ? { name: v.key, own: true } : undefined;
}

export function valuesOf(w: World, id: string): P.AgentEnvValue[] {
  return ((w as Inner).agentEnv ??= {})[id] ?? [];
}

/** The world's own values for an agent, as a data set starts with them. */
export function seed(w: World, id: string, values: P.AgentEnvValue[]) {
  ((w as Inner).agentEnv ??= {})[id] = values;
  dress(w, id);
}

function dress(w: World, id: string) {
  const a = w.agents.find((x) => x.id === id);
  if (!a) return;
  const key = a.installed ? keyOf(id, valuesOf(w, id)) : undefined;
  const keyed = ((w as Inner & { keyed?: Set<string> }).keyed ??= new Set());
  if (key) {
    a.apiKey = key;
    if (a.problem === 'not-signed-in' && !a.signedOutAt) {
      delete a.problem;
      delete a.signIn;
      keyed.add(id);
    }
  } else if (a.apiKey?.own) {
    delete a.apiKey;
    // Signed in only by its key: its own look says it is signed out again.
    if (keyed.delete(id)) a.problem = 'not-signed-in';
  }
}

/** r16-devin, for the checks: `window.__lumenEnvRead[<agent id> or '*']` makes the next reads fail (`fail`: the words), answer late
 *  (`delays`: ms for each next read, in turn) or answer other values (`answers`, in turn), as a slow or dead engine
 *  would. Nothing set: the answer at once. */
interface EnvHook {
  fail?: string;
  delays?: number[];
  answers?: P.AgentEnvValue[][];
}
function read(id: string, now: { agentId: string; values: P.AgentEnvValue[]; store: 'keystore' | 'file' }) {
  const all = typeof window !== 'undefined' ? (window as { __lumenEnvRead?: Record<string, EnvHook> }).__lumenEnvRead : undefined;
  const h = all?.[id] ?? all?.['*'];
  if (!h) return now;
  const fail = h.fail;
  const values = h.answers?.length ? h.answers.shift()! : now.values;
  const answer = () => {
    if (fail) throw new EngineError('unavailable', fail);
    return { ...now, agentId: id, values };
  };
  const ms = h.delays?.shift() ?? 0;
  if (!ms) return answer();
  return new Promise((ok, no) => setTimeout(() => {
    try {
      ok(answer());
    } catch (e) {
      no(e);
    }
  }, ms));
}

export function handle(m: Inside, method: P.Method, p: Record<string, unknown>): unknown {
  const w = m.w as Inner;
  const id = String(p.agentId ?? '');
  if (!w.agents.some((a) => a.id === id)) throw new EngineError('not-found', `no agent ${id}`);
  if (method === 'agent.env') return read(id, { agentId: id, values: valuesOf(w, id), store: store() });
  const values = (p.values as P.AgentEnvValue[]) ?? [];
  if (values.length > 32) throw new EngineError('bad-request', 'at most 32 values');
  const seen = new Set<string>();
  for (const v of values) {
    const k = (v.key ?? '').trim();
    if (!good(k) || seen.has(k.toUpperCase())) throw new EngineError('bad-request', `${v.key}: a name is letters, digits and _, not starting with a digit or LUMEN_, and each once`);
    seen.add(k.toUpperCase());
    if (k.toUpperCase().includes('OAUTH')) throw new EngineError('bad-request', `${k}: Lumen never keeps a sign-in's token. Sign in inside the agent itself, or give an API key you made with its company.`);
    if (v.value !== undefined && /[\n\r\0]/.test(v.value)) throw new EngineError('bad-request', `${v.key}: a value on one line`);
  }
  const was = valuesOf(w, id);
  const secrets = (w.agentSecrets ??= {});
  const kept: P.AgentEnvValue[] = [];
  for (const v of values) {
    const key = v.key.trim();
    if (v.secret) {
      const had = was.some((x) => x.key === key && x.secret && x.set);
      if (v.value) secrets[`${id}/${key}`] = v.value;
      else if (!had) throw new EngineError('bad-request', `${key}: the secret's value`);
      kept.push({ key, secret: true, set: true });
    } else kept.push({ key, value: v.value ?? '' });
  }
  for (const x of was) if (x.secret && !kept.some((k) => k.secret && k.key === x.key)) delete secrets[`${id}/${x.key}`];
  (w.agentEnv ??= {})[id] = kept;
  const a = w.agents.find((x) => x.id === id);
  if (a) delete a.signedOutAt;
  dress(w, id);
  m.emit('agents', { agents: w.agents });
  return { agentId: id, values: kept, store: store() };
}
