// Installing, updating and signing in agents (docs/AGENTSETUP.md): the runtime checks of their methods, event and
// objects. Not in the first script: the tests merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { arr, bool, id, int, lit, num, obj, opt, str, type Check } from './schema';

const time = num;
const empty = obj({});
export const AgentJobStep = obj({
  id: str,
  title: str,
  command: opt(str),
  state: lit('waiting', 'working', 'done', 'failed', 'skipped'),
  output: opt(arr(str)),
  exitCode: opt(int),
});
export const AgentJob = obj({
  id,
  agentId: str,
  kind: lit('install', 'update', 'signIn'),
  state: lit('working', 'done', 'failed', 'stopped'),
  startedAt: time,
  endedAt: opt(time),
  steps: arr(AgentJobStep),
  way: opt(str),
  link: opt(str),
  code: opt(str),
  asks: opt(str),
  words: opt(str),
  before: opt(str),
  after: opt(str),
  left: opt(arr(str)),
  machineId: opt(id),
});
const AgentWay = obj({ id: str, label: str, detail: opt(str), commands: arr(str) });
export const AgentPlan = obj({
  agentId: str,
  machine: str,
  install: opt(AgentWay),
  installNote: opt(str),
  update: opt(AgentWay),
  signIn: opt(arr(AgentWay)),
  signInNote: opt(str),
  site: str,
  foundAt: opt(str),
  chosen: opt(str),
  installWays: opt(arr(AgentWay)),
  lookedFor: opt(arr(str)),
  lookedIn: opt(arr(str)),
});
const agentId = obj({ agentId: str });
const job = obj({ job: AgentJob });
const nullable = (c: Check<string>): Check<string | null> => ((v, p, x) => (v === null ? undefined : c(v, p, x))) as Check<string | null>;

export const SETUP_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'agent.plan': { params: agentId, reply: AgentPlan },
  'agent.install': { params: obj({ agentId: str, way: opt(str) }), reply: job },
  'agent.update': { params: agentId, reply: job },
  'agent.signIn': { params: obj({ agentId: str, way: opt(str) }), reply: job },
  'agent.input': { params: obj({ id, text: str }), reply: empty },
  'agent.stop': { params: obj({ id }), reply: empty },
  'agent.jobs': { params: empty, reply: obj({ jobs: arr(AgentJob) }) },
  'agent.path': { params: obj({ agentId: str, path: nullable(str) }), reply: AgentPlan },
  // r22-updates
  'agent.autoUpdate': { params: obj({ id: str, on: bool }), reply: empty },
  'agent.checkLatest': { params: empty, reply: empty },
};
export const SETUP_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = { 'agent.job': job };
export const SETUP_OBJECTS = { AgentJob, AgentPlan } as const;
