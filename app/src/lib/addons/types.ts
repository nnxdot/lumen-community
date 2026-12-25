// ADDONS.md (round 19, lane addons-core): the app's mirror of lumen-proto's add-on types (crates/lumen-proto/src/addon.rs).
// The runtime checks are in ../protocol/schema-addons.ts; the fixtures in fixtures/protocol/ hold one of each.
import type { Attention, Entry, Id, Time } from '../protocol/types';

type Empty = Record<string, never>;

export type AddonOrigin = 'mine' | 'agent' | 'imported';
export type AddonPartKind =
  | 'pane' | 'card' | 'command' | 'template' | 'badge' | 'usage' | 'hook' | 'tools' | 'notify-action' | 'share' | 'look';
export type AddonOn = 'computer' | 'phone' | 'fold' | 'all';
export type AddonWhen =
  | 'turn.finished' | 'turn.failed' | 'request.waiting' | 'question.waiting' | 'thread.message' | 'file.changed' | 'log.line' | 'schedule';
export type AddonTone = 'ok' | 'warn' | 'bad' | 'info';

export interface AddonCredit { for: 'font' | 'icons' | 'picture' | 'code'; name: string; author?: string; licence?: string; link?: string }

export interface AddonMatch { project?: string; agent?: string; path?: string; file?: string; pattern?: string; cron?: string }

/** One part (ADDONS.md §3.1): one shape for every kind; each kind reads the fields its row names. */
export interface AddonPart {
  kind: AddonPartKind;
  id: string;
  on?: AddonOn[]; // left out: ["all"]
  title?: string;
  entry?: string;
  icon?: string;
  scope?: 'thread' | 'global';
  height?: number;
  name?: string;
  description?: string;
  template?: string;
  handler?: string;
  text?: string;
  every?: number;
  label?: string;
  when?: AddonWhen;
  match?: AddonMatch;
  agents?: 'all' | string[];
  bots?: boolean;
  prompt?: string;
  thread?: 'pick' | 'new';
  theme?: string;
}

/** What it asks for, or was granted (ADDONS.md §3.2). `logic` is core's addition: it runs its logic.js. */
export interface AddonPermissions {
  threads?: 'read' | 'write';
  net?: string[];
  files?: { project: string; path: string; mode: 'read' | 'write' }[];
  commands?: boolean;
  notify?: boolean;
  secrets?: string[];
  events?: AddonWhen[];
  logic?: boolean;
}

export interface AddonManifest {
  format: 'lumen-addon/1';
  id: string;
  name: string;
  version: string;
  description?: string;
  author?: string;
  licence?: string;
  credits?: AddonCredit[];
  icon?: string;
  logic?: string;
  parts: AddonPart[];
  permissions?: AddonPermissions;
}

/** A part as a device is told of it: every field of the part as the manifest gives it, and whether it runs. */
export interface AddonPartInfo extends AddonPart {
  active: boolean;
  /** Why not: the permission it waits for ("logic", "events:turn.finished", "notify"), or "off". */
  why?: string;
}

export interface AddonHeld { version: string; hash: string; asked: AddonPermissions; adds: string[] }

export interface AddonInfo {
  project?:string;
  history?:Record<string,string>;
  id: string;
  name: string;
  version: string;
  description?: string;
  author?: string;
  licence?: string;
  credits?: AddonCredit[];
  icon?: string;
  origin: AddonOrigin;
  hash: string;
  parts: AddonPartInfo[];
  asked: AddonPermissions;
  granted: AddonPermissions;
  enabled: boolean;
  /** Her paired devices, each with its name and whether the add-on is on there. */
  devices?: Record<string, { name: string; on: boolean }>;
  /** It has logic (a logic.js that runs on the computer). */
  logic?: boolean;
  held?: AddonHeld;
  /** The names of the secrets she has set; never a value. */
  secretsSet?: string[];
  installedAt: Time;
  updatedAt: Time;
}

export interface AddonProblem { field: string; problem: string }

/** A `.lumen-addon` file. */
export interface AddonFile { format: 'lumen-addon-file/1'; manifest: unknown; files: Record<string, string> }

/** The install card: a pending of type `addon` in a thread (`threadId` "" for one shown in Settings). */
export interface AddonPending {
  type: 'addon';
  id: Id;
  threadId: Id;
  at: Time;
  addonId: string;
  name: string;
  version: string;
  hash: string;
  description?: string;
  parts: AddonPartInfo[];
  asked: AddonPermissions;
  /** An update: the version it would replace, and what it adds. */
  from?: string;
  adds?: string[];
  /** The new version as `addons.list` would give it, nothing granted. */
  addon: AddonInfo;
}

export interface AddonExample {
  id: string;
  name: string;
  version: string;
  description?: string;
  author?: string;
  licence?: string;
  credits?: AddonCredit[];
  icon?: string;
  parts: AddonPartInfo[];
  asked: AddonPermissions;
  installed: boolean;
}

export interface AddonThreadItem {
  id: Id;
  title: string;
  projectId?: Id;
  projectName?: string;
  agentId: string;
  agentName: string;
  run: 'idle' | 'working' | 'waiting' | 'failed';
  createdAt: Time;
  updatedAt: Time;
  done: boolean;
  /** What it needs of her, as her row says it. */
  attention: Attention;
  change?: { files: number; add: number; del: number };
}

/** A message an add-on posted: a notice `addon-note` with this as `addon`. */
export interface AddonNote { addonId: string; name: string; text: string }

export interface AddonMethods {
  'addons.list': { params: Empty; reply: { addons: AddonInfo[]; device?: string } };
  'addon.manage': {params:{id:string; current:string; restore?:string; project?:string};reply:{addon:AddonInfo}};
  'addon.keep': { params: { id: string }; reply: { addon: AddonInfo } };
  'addon.files': { params: { id: string; hash: string }; reply: { files: Record<string, string> } };
  'addon.check': { params: { manifest: unknown; files?: Record<string, string> }; reply: { ok: boolean; problems: AddonProblem[] } };
  'addon.install': { params: { file: AddonFile | string }; reply: { addon: AddonInfo } };
  'addon.write': { params: { threadId?: Id; manifest: unknown; files?: Record<string, string> }; reply: { pendingId?: Id; addon?: AddonInfo } };
  'addon.allow': { params: { id: string; version: string; grant?: AddonPermissions }; reply: { addon: AddonInfo } };
  'addon.enable': { params: { id: string; enabled: boolean; device?: string }; reply: { addon: AddonInfo } };
  'addon.revoke': { params: { id: string; permission: string }; reply: { addon: AddonInfo } };
  'addon.remove': { params: { id: string; keepLooks?: boolean }; reply: Empty };
  'addon.export': { params: { id: string }; reply: { file: AddonFile } };
  'addon.secret': { params: { id: string; name: string; value: string }; reply: { addon: AddonInfo } };
  'addon.call': { params: { id: string; handler: string; args?: unknown }; reply: unknown };
  'addon.fetch': { params: { id: string; url: string; method?: string; headers?: Record<string, string>; body?: string }; reply: { status: number; headers: Record<string, string>; body: string } };
  'addon.storage': { params: { id: string; op: 'get' | 'set' | 'delete' | 'list'; key?: string; value?: unknown }; reply: { value?: unknown; keys?: string[] } };
  'addon.post': { params: { id: string; threadId: Id; text: string }; reply: { entryId: Id } };
  'addons.examples': { params: Empty; reply: { examples: AddonExample[] } };
  'addon.example': { params: { id: string; threadId?: Id }; reply: { pending: AddonPending } };
  'addon.threads': { params: { id: string; limit?: number }; reply: { threads: AddonThreadItem[] } };
  'addon.thread': { params: { id: string; threadId: Id; limit?: number }; reply: { thread: AddonThreadItem; entries: Entry[] } };
}

export interface AddonEvents {
  addons: Empty;
  'addon.badge': { addonId: string; threadId: Id; text: string; tone: AddonTone };
  'addon.usage': { addonId: string; partId: string; used: number; limit: number; unit: string; resetsAt?: Time };
  'addon.notify': { addonId: string; partId?: string; title: string; body: string; threadId?: Id; actions: { partId: string; title: string }[] };
  'addon.say': { addonId: string; partId: string; data: unknown };
}
