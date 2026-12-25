// Cloud (docs/CLOUD.md): the runtime checks of its methods and event. Not in the first script: the MockEngine does not
// check these, and the engine does; they load with the tests that merge them over schema.ts's METHODS and EVENTS.
import type * as P from './types';
import { arr, bool, id, int, lit, num, obj, opt, str, type Check } from './schema';

import { UpdateState } from './schema-updates';
const time = num;
const nullable = <T>(check:Check<T>):Check<T|null> => (v,p,c)=>{ if(v !== null) check(v,p,c); };
const Queue = obj({jobs:arr(obj({key:str,version:str,minute:nullable(int)})),message:str});
const Snapshot = obj({
  metrics:obj({cpu:num,total:num,used:num,free:nullable(num),disk:nullable(num),gpu:nullable(num)}),
  service:bool,update:UpdateState,queue:Queue,crashes:int,failed:int,elapsed:num,
  agents:arr(obj({id:str,name:str,bot:bool,version:nullable(str),latest:nullable(str),way:nullable(str),available:bool})),
  addons:arr(obj({id:str,name:str,version:str,enabled:bool,available:nullable(str),held:nullable(obj({version:str,adds:arr(str)}))})),
  schedules:arr(obj({name:str,next:nullable(num)}))
});

const provider = lit('hetzner', 'digitalocean', 'azure');
const CloudSubscription = obj({ id: str, name: str, why: opt(str) });
const Money = obj({ amount: num, currency: str });
const CloudSize = obj({ id: str, cpus: int, memoryGb: num, diskGb: int, monthly: opt(Money), places: opt(arr(str)), suggested: opt(bool) });
const CloudPlace = obj({ id: str, name: str });
const CloudStep = obj({
  id: lit('downloaded', 'checked', 'installed', 'started', 'joined', 'ready'),
  state: lit('waiting', 'working', 'done', 'failed', 'late'),
  startedAt: opt(time),
  endedAt: opt(time),
  limitSecs: int,
  why: opt(str),
});
const CloudSetup = obj({ steps: arr(CloudStep), log: opt(arr(str)), heardAt: opt(time), script: opt(int), engineBuild: opt(int) });
const CloudServer = obj({
  id,
  provider,
  name: str,
  size: CloudSize,
  place: CloudPlace,
  askedAt: time,
  runningAt: opt(time),
  joinedAt: opt(time),
  stage: lit('asked', 'making', 'setting-up', 'joined', 'failed', 'gone'),
  power: opt(lit('on', 'off', 'starting', 'stopping')),
  member: opt(id),
  machineId: opt(id),
  problem: opt(str),
  busy: opt(lit('on', 'off', 'delete')),
  setup: opt(CloudSetup),
  existing: opt(bool),
  way: opt(lit('ssh', 'command', 'run-command')),
});
const way = lit('ssh', 'command', 'run-command');
const CloudMachine = obj({
  provider,
  providerId: str,
  name: str,
  place: opt(str),
  size: opt(str),
  cpus: opt(int),
  memoryGb: opt(num),
  monthly: opt(Money),
  power: opt(lit('on', 'off', 'starting', 'stopping')),
  os: opt(lit('linux', 'windows', 'other')),
  system: opt(str),
  address: opt(str),
  createdAt: opt(time),
  member: opt(id),
  ways: opt(arr(way)),
  why: opt(str),
  console: opt(str),
});
const CloudHostKey = obj({ kind: str, fingerprint: str, known: opt(bool), address: str, port: int });
const CloudOther = obj({ provider, providerId: str, name: str, size: opt(str), place: opt(str), createdAt: opt(time) });
const CloudState = obj({
  ready: lit('yes', 'not-built', 'no-keystore'),
  relay: bool,
  providers: arr(obj({ provider, token: bool, problem: opt(str), account: opt(str), signingIn: opt(bool), subscriptions: opt(arr(CloudSubscription)) })),
  servers: arr(CloudServer),
  others: opt(arr(CloudOther)),
  machines: opt(arr(CloudMachine)),
});
const CloudOffers = obj({ provider, sizes: arr(CloudSize), places: arr(CloudPlace) });
const MachineUpkeep = obj({ helper: bool, needed: bool, packages: opt(arr(str)), since: opt(time), running: int, restartingAt: opt(time) });
const empty = obj({});

export const CLOUD_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'cloud.get': { params: empty, reply: CloudState },
  'cloud.token': { params: obj({ provider, token: str }), reply: CloudState },
  'cloud.offers': { params: obj({ provider, place: opt(str) }), reply: CloudOffers },
  'cloud.signIn': { params: obj({ provider, tenant: opt(str) }), reply: obj({ address: str }) },
  'cloud.subscription': { params: obj({ provider, id: str }), reply: CloudState },
  'cloud.create': { params: obj({ provider, size: str, place: str, name: opt(str) }), reply: obj({ server: CloudServer }) },
  'cloud.power': { params: obj({ id, on: bool }), reply: CloudState },
  'cloud.delete': { params: obj({ id: opt(id), provider: opt(provider), providerId: opt(str) }), reply: CloudState },
  'cloud.forget': { params: obj({ id }), reply: CloudState },
  'cloud.retry': { params: obj({ id }), reply: obj({ server: CloudServer }) },
  'cloud.refresh': { params: empty, reply: CloudState },
  'cloud.hostKey': { params: obj({ provider, providerId: str, address: opt(str), port: opt(int) }), reply: CloudHostKey },
  'cloud.setUp': {
    params: obj({ provider, providerId: str, way, user: opt(str), address: opt(str), port: opt(int), hostKey: opt(str) }),
    reply: obj({ server: CloudServer, command: opt(str), until: opt(time) }),
  },
  'machine.inspect': {params:obj({machineId:id,check:opt(bool)}),reply:Snapshot},
  'machine.queue': {params:obj({machineId:id,key:str,cancel:opt(bool),version:opt(str),minute:opt(int)}),reply:Queue},
  'machine.upkeep': { params: obj({ machineId: opt(id) }), reply: MachineUpkeep },
  'machine.restart': { params: obj({ machineId: opt(id), stops: int }), reply: empty },
};
export const CLOUD_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  cloud: obj({ cloud: CloudState }),
};

// Compile-time: each check describes its hand-written type.
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
type Of<C> = C extends { __t?: [infer X] } ? X : never;
const sameShapes: {
  state: Same<Of<typeof CloudState>, P.CloudState>;
  server: Same<Of<typeof CloudServer>, P.CloudServer>;
  offers: Same<Of<typeof CloudOffers>, P.CloudOffers>;
  upkeep: Same<Of<typeof MachineUpkeep>, P.MachineUpkeep>;
  machine: Same<Of<typeof CloudMachine>, P.CloudMachine>;
  hostKey: Same<Of<typeof CloudHostKey>, P.CloudHostKey>;
} = { state: true, server: true, offers: true, upkeep: true, machine: true, hostKey: true };
void sameShapes;
