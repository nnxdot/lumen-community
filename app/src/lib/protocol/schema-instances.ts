// r11-more (AGENTSETUP.md, "Several of one agent"): the runtime checks of `instance.put`, `instance.remove` and
// `programs.find`. Not in the first script: the tests merge them over schema.ts's METHODS and OBJECTS.
import type * as P from './types';
import { Agent, AgentInstance, arr, bool, lit, obj, opt, str, type Check } from './schema';

const empty = obj({});
const EnvValue = obj({ key: str, value: opt(str), secret: opt(bool), set: opt(bool) });
const envReply = obj({ agentId: str, values: arr(EnvValue), store: lit('keystore', 'file') });
export const INSTANCES_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'instance.put': { params: obj({ id: opt(str), base: opt(str), name: str, home: opt(str), program: opt(str) }), reply: obj({ instance: AgentInstance, agent: Agent }) },
  'instance.remove': { params: obj({ id: str }), reply: empty },
  'programs.find': { params: obj({ names: arr(str) }), reply: obj({ found: arr(str) }) },
  // r13-agents: an agent's own environment values.
  'agent.env': { params: obj({ agentId: str }), reply: envReply },
  'agent.envSet': { params: obj({ agentId: str, values: arr(EnvValue) }), reply: envReply },
};
export const INSTANCES_OBJECTS = { AgentInstance } as const;
