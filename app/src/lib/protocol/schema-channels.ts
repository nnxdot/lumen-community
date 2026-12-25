// A bot outside the app (docs/CHANNELS.md): the runtime checks of its methods, events and objects. Not in the first
// script: they load with the tests that merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { arr, bool, id, int, lit, num, obj, opt, str, type Check } from './schema';

const style = obj({preset:str,custom:str,length:str,humor:str,emoji:str,remember:bool,memory:str});
const access = lit('plan', 'acceptEdits', 'auto', 'fullAccess');
const kind = lit('telegram', 'discord', 'slack');
export const ChannelOwner = obj({ id: str, name: str, at: num });
export const BotChannel = obj({
  kind,
  on: bool,
  token: bool,
  appToken: opt(bool),
  state: lit('off', 'connecting', 'binding', 'ready', 'failed'),
  problem: opt(str),
  handle: opt(str),
  owner: opt(ChannelOwner),
  claim: opt(ChannelOwner),
  code: opt(str),
  codeUntil: opt(num),
  access,
  approvals: opt(bool),
  profile: opt(str),
});
export const BotChannels = obj({ botId: id, channels: arr(BotChannel), keystore: bool });
export const Hook = obj({
  id,
  name: str,
  botId: opt(id),
  scheduleId: opt(id),
  text: opt(str),
  access,
  on: bool,
  perHour: int,
  ci: opt(bool),
  createdAt: num,
  lastAt: opt(num),
  count: int,
  refused: opt(int),
});
const ChannelPut = obj({
  botId: id,
  kind,
  on: opt(bool),
  token: opt(str),
  appToken: opt(str),
  access: opt(access),
  approvals: opt(bool),
  bind: opt(bool),
  unbind: opt(bool),
  confirm: opt(bool),
});
const empty = obj({});
const made = obj({ hook: Hook, url: opt(str) });

export const CHANNELS_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'channel.lumi': {
    params: obj({botId:id, op:lit('local','get','start','confirm','add','remove','default','access','unlink','deliver','decline','autoReports','style'),style:opt(style), autoReports:opt(bool), destination:opt(obj({machineId:id,threadId:opt(id),projectId:opt(id),agentId:opt(str),title:opt(str),access})), threadId:opt(id), id:opt(str), nonce:opt(str), access:opt(access)}),
    reply: obj({styles:opt(arr(obj({id,style}))),autoReports:opt(arr(id)),threadId:opt(id),reports:opt(arr(obj({suggested:opt(id),nonce:str,botId:id,request:str,report:str}))),receipt:opt(str),linked:opt(bool),code:opt(str), name:opt(str), id:opt(str), nonce:opt(str), owner:opt(str), bots:arr(obj({id,name:str,access}))}),
  },
  'channel.get': { params: obj({ botId: id }), reply: BotChannels },
  'channel.put': { params: ChannelPut, reply: BotChannels },
  'channel.remove': { params: obj({ botId: id, kind }), reply: BotChannels },
  'hook.list': { params: empty, reply: obj({ hooks: arr(Hook), address: opt(str) }) },
  'hook.create': { params: obj({ name: str, botId: id, text: str, access: opt(access), perHour: opt(int) }), reply: made },
  'hook.update': {
    params: obj({ id, name: opt(str), text: opt(str), access: opt(access), on: opt(bool), perHour: opt(int), newAddress: opt(bool) }),
    reply: made,
  },
  'hook.remove': { params: obj({ id }), reply: empty },
  'bot.repos': { params: obj({ id, repos: opt(arr(id)) }), reply: obj({ repos: arr(id), prefix: str }) },
};
export const CHANNELS_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  channels: obj({ channels: BotChannels }),
  hook: obj({ hook: Hook }),
  'hook.gone': obj({ id }),
};
export const CHANNELS_OBJECTS = { BotChannel, BotChannels, Hook } as const;

// Compile-time: each check describes its hand-written type.
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
type Of<C> = C extends { __t?: [infer X] } ? X : never;
const sameShapes: { channel: Same<Of<typeof BotChannel>, P.BotChannel>; hook: Same<Of<typeof Hook>, P.Hook> } = { channel: true, hook: true };
void sameShapes;
