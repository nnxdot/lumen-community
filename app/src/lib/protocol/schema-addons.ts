// ADDONS.md (round 19, lane addons-core): the runtime checks of the add-ons' methods, events and objects. Not in the
// first script: they load with the tests that merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { Attention as P_Attention, Entry, arr, bool, dict, int, lit, num, obj, oneOf, opt, str, type Check } from './schema';

const json: Check<unknown> = () => {};
const kind = lit('pane', 'card', 'command', 'template', 'badge', 'usage', 'hook', 'tools', 'notify-action', 'share', 'look');
const on = lit('computer', 'phone', 'fold', 'all');
const when = lit('turn.finished', 'turn.failed', 'request.waiting', 'question.waiting', 'thread.message', 'file.changed', 'log.line', 'schedule');
const credit = obj({ for: lit('font', 'icons', 'picture', 'code'), name: str, author: opt(str), licence: opt(str), link: opt(str) });
export const AddonPermissions = obj({
  threads: opt(lit('read', 'write')),
  net: opt(arr(str)),
  files: opt(arr(obj({ project: str, path: str, mode: lit('read', 'write') }))),
  commands: opt(bool),
  notify: opt(bool),
  secrets: opt(arr(str)),
  events: opt(arr(when)),
  logic: opt(bool),
});
const partInfo = obj({
  kind,
  id: str,
  on: opt(arr(on)),
  title: opt(str),
  entry: opt(str),
  icon: opt(str),
  scope: opt(lit('thread', 'global')),
  height: opt(int),
  name: opt(str),
  description: opt(str),
  template: opt(str),
  handler: opt(str),
  text: opt(str),
  every: opt(int),
  label: opt(str),
  when: opt(when),
  match: opt(obj({ project: opt(str), agent: opt(str), path: opt(str), file: opt(str), pattern: opt(str), cron: opt(str) })),
  agents: opt(oneOf(str, arr(str))),
  bots: opt(bool),
  prompt: opt(str),
  thread: opt(lit('pick', 'new')),
  theme: opt(str),
  active: bool,
  why: opt(str),
});
export const AddonInfo = obj({
  project:opt(str),history:opt(dict(str)),
  id: str,
  name: str,
  version: str,
  description: opt(str),
  author: opt(str),
  licence: opt(str),
  credits: opt(arr(credit)),
  icon: opt(str),
  origin: lit('mine', 'agent', 'imported'),
  hash: str,
  parts: arr(partInfo),
  asked: AddonPermissions,
  granted: AddonPermissions,
  enabled: bool,
  devices: opt(dict(obj({ name: str, on: bool }))),
  logic: opt(bool),
  held: opt(obj({ version: str, hash: str, asked: AddonPermissions, adds: arr(str) })),
  secretsSet: opt(arr(str)),
  installedAt: num,
  updatedAt: num,
});
export const AddonPending = obj({
  type: lit('addon'),
  id: str,
  threadId: str,
  at: num,
  addonId: str,
  name: str,
  version: str,
  hash: str,
  description: opt(str),
  parts: arr(partInfo),
  asked: AddonPermissions,
  from: opt(str),
  adds: opt(arr(str)),
  addon: AddonInfo,
});
const file = obj({ format: str, manifest: json, files: dict(str) });
const problem = obj({ field: str, problem: str });
const one = obj({ addon: AddonInfo });
const empty = obj({});
const files = opt(dict(str));
const threadItem = obj({
  id: str,
  title: str,
  projectId: opt(str),
  projectName: opt(str),
  agentId: str,
  agentName: str,
  run: lit('idle', 'working', 'waiting', 'failed'),
  createdAt: num,
  updatedAt: num,
  done: bool,
  attention: P_Attention,
  change: opt(obj({ files: int, add: int, del: int })),
});
const example = obj({
  id: str,
  name: str,
  version: str,
  description: opt(str),
  author: opt(str),
  licence: opt(str),
  credits: opt(arr(credit)),
  icon: opt(str),
  parts: arr(partInfo),
  asked: AddonPermissions,
  installed: bool,
});

export const ADDON_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'addons.list': { params: empty, reply: obj({ addons: arr(AddonInfo), device: opt(str) }) },
  'addon.manage': {params:obj({id:str,current:str,restore:opt(str),project:opt(str)}),reply:one},
  'addon.keep': { params: obj({ id: str }), reply: one },
  'addon.files': { params: obj({ id: str, hash: str }), reply: obj({ files: dict(str) }) },
  'addon.check': { params: obj({ manifest: json, files }), reply: obj({ ok: bool, problems: arr(problem) }) },
  'addon.install': { params: obj({ file: oneOf(file, str) }), reply: one },
  'addon.write': { params: obj({ threadId: opt(str), manifest: json, files }), reply: obj({ pendingId: opt(str), addon: opt(AddonInfo) }) },
  'addon.allow': { params: obj({ id: str, version: str, grant: opt(AddonPermissions) }), reply: one },
  'addon.enable': { params: obj({ id: str, enabled: bool, device: opt(str) }), reply: one },
  'addon.revoke': { params: obj({ id: str, permission: str }), reply: one },
  'addon.remove': { params: obj({ id: str, keepLooks: opt(bool) }), reply: empty },
  'addon.export': { params: obj({ id: str }), reply: obj({ file }) },
  'addon.secret': { params: obj({ id: str, name: str, value: str }), reply: one },
  'addon.call': { params: obj({ id: str, handler: str, args: opt(json) }), reply: json },
  'addon.fetch': {
    params: obj({ id: str, url: str, method: opt(str), headers: opt(dict(str)), body: opt(str) }),
    reply: obj({ status: int, headers: dict(str), body: str }),
  },
  'addon.storage': {
    params: obj({ id: str, op: lit('get', 'set', 'delete', 'list'), key: opt(str), value: opt(json) }),
    reply: obj({ value: opt(json), keys: opt(arr(str)) }),
  },
  'addon.post': { params: obj({ id: str, threadId: str, text: str }), reply: obj({ entryId: str }) },
  'addons.examples': { params: empty, reply: obj({ examples: arr(example) }) },
  'addon.example': { params: obj({ id: str, threadId: opt(str) }), reply: obj({ pending: AddonPending }) },
  'addon.threads': { params: obj({ id: str, limit: opt(int) }), reply: obj({ threads: arr(threadItem) }) },
  'addon.thread': { params: obj({ id: str, threadId: str, limit: opt(int) }), reply: obj({ thread: threadItem, entries: arr(Entry) }) },
};
export const ADDON_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  addons: empty,
  'addon.badge': obj({ addonId: str, threadId: str, text: str, tone: lit('ok', 'warn', 'bad', 'info') }),
  'addon.usage': obj({ addonId: str, partId: str, used: num, limit: num, unit: str, resetsAt: opt(num) }),
  'addon.notify': obj({ addonId: str, partId: opt(str), title: str, body: str, threadId: opt(str), actions: arr(obj({ partId: str, title: str })) }),
  'addon.say': obj({ addonId: str, partId: str, data: json }),
};
export const ADDON_OBJECTS = { AddonInfo, AddonPending, AddonPermissions } as const;
