// Round 19, lane addons-manage: every word of Settings → Add-ons, an add-on's page and the install card. The words
// for what a permission lets an add-on do are the heart of it: plain, short, and honest about the worst it could do
// with what it is given. They are built from the permission itself (`grantLines`), so the install card, the import
// page and an add-on's page always say the same thing.
import type { AddonInfo, Device, On, Origin, PartInfo, PartKind, PermissionKey, Permissions } from './standin';

const list = (xs: string[]) => (xs.length <= 1 ? (xs[0] ?? '') : xs.length === 2 ? `${xs[0]} and ${xs[1]}` : `${xs.slice(0, -1).join(', ')} and ${xs.at(-1)}`);
const n = (k: number, one: string, many: string) => `${k} ${k === 1 ? one : many}`;

/** One permission in words: a short title and what it really lets the add-on do. */
export interface GrantLine {
  key: PermissionKey;
  title: string;
  text: string;
  /** The words that need a second look (it can change things, run things, or send things out). */
  strong?: boolean;
}

const WHEN: Record<string, string> = {
  'turn.finished': 'an agent replies',
  'turn.failed': 'a turn fails',
  'request.waiting': 'a request waits for you',
  'question.waiting': 'a question waits for you',
  'thread.message': 'a message is added to a thread',
  'file.changed': 'a file changes in a project',
  'log.line': 'a line is written to a log',
  schedule: 'its schedule comes round',
};
export const whenWords = (w: string) => WHEN[w] ?? w;

/** A host as she will read it: "*.sentry.io" is "any address ending in sentry.io". */
export const hostWords = (h: string) => (h.startsWith('*.') ? `any address ending in ${h.slice(2)}` : h);
const fileWhere = (project: string, path: string) => `${path === '**' || path === '' ? 'every file' : path} in ${project === '*' ? 'every project' : project}`;

/** Each permission in `p`, in a fixed order, in words. `name` is the add-on's name. */
export function grantLines(p: Permissions, name: string): GrantLine[] {
  const out: GrantLine[] = [];
  if (p.threads === 'read')
    out.push({ key: 'threads', title: 'Read your threads', text: 'See the title and every message of each thread on this computer, and which one is open.' });
  if (p.threads === 'write')
    out.push({ key: 'threads', title: 'Read and post in your threads', text: `See the title and every message of each thread, and add messages to them. What it adds is marked as from ${name}, never as from you or an agent.`, strong: true });
  const reads = (p.files ?? []).filter((f) => f.mode === 'read');
  const writes = (p.files ?? []).filter((f) => f.mode === 'write');
  if (reads.length) out.push({ key: 'files', title: 'Read files', text: `Read ${list(reads.map((f) => fileWhere(f.project, f.path)))}.` });
  if (writes.length) out.push({ key: 'files', title: 'Change files', text: `Read, change and add ${list(writes.map((f) => fileWhere(f.project, f.path)))}. A change is made at once; nothing asks you first.`, strong: true });
  if (p.net?.length)
    out.push({ key: 'net', title: p.net.length === 1 ? 'Reach one website' : `Reach ${p.net.length} websites`, text: `Send and receive through Lumen to ${list(p.net.map(hostWords))}, over https and nowhere else. Anything it can read could be sent there.`, strong: true });
  if (p.secrets?.length)
    out.push({ key: 'secrets', title: p.secrets.length === 1 ? 'Use a secret you type' : `Use ${p.secrets.length} secrets you type`, text: `${list(p.secrets)}. You type ${p.secrets.length === 1 ? 'it' : 'them'} on its page. Lumen puts ${p.secrets.length === 1 ? 'it' : 'them'} only into its requests to the websites above; it can't show ${p.secrets.length === 1 ? 'it' : 'them'}, and you can't read ${p.secrets.length === 1 ? 'it' : 'them'} back.` });
  if (p.commands)
    out.push({ key: 'commands', title: 'Run commands', text: 'Run commands in your projects, under the same access rules as your agents there. Where an agent would ask you first, it asks you too. It can never allow a request, answer one, or change an access level.', strong: true });
  if (p.notify) out.push({ key: 'notify', title: 'Show notifications', text: 'Show notifications on this computer and your phone.' });
  // Core's `logic` permission (ADDONS.md §11): an add-on with logic.js asks for it, and none of its code runs without it.
  if (p.logic) out.push({ key: 'logic', title: 'Run code of its own', text: 'Run its own code on this computer, sealed off from your files, programs and the internet. It reaches only what is granted here.' });
  if (p.events?.length) out.push({ key: 'events', title: 'Know when things happen', text: `Run its own code on this computer when ${list(p.events.map(whenWords))}.` });
  return out;
}

/** The permissions in `asked` that are not in `granted`, one key at a time (what Grant offers). */
export function notGranted(asked: Permissions, granted: Permissions): PermissionKey[] {
  const keys = Object.keys(asked) as PermissionKey[];
  return keys.filter((k) => {
    const a = asked[k];
    if (a === undefined || a === false || (Array.isArray(a) && !a.length)) return false;
    const g = granted[k];
    if (g === undefined || g === false) return true;
    if (k === 'threads') return a === 'write' && g === 'read';
    if (Array.isArray(a) && Array.isArray(g)) return a.length > g.length;
    return false;
  });
}

export const ORIGIN: Record<Origin, { label: string; line: string }> = {
  mine: { label: 'Yours', line: "You added it from Lumen's examples or wrote it yourself." },
  agent: { label: 'Made by an agent', line: 'An agent wrote it for you in a thread.' },
  imported: { label: 'From a file', line: 'Someone else made it. It shows its screens and nothing more until you grant a permission below, one at a time.' },
};

const DEVICE: Record<Device, string> = { computer: 'On this computer', phone: 'On your phone', fold: 'On a Fold or tablet' };
export const deviceWords = (d: Device) => DEVICE[d];

const KIND: Record<PartKind, (p: PartInfo) => string> = {
  pane: (p) => `A pane, ${quote(p.title ?? p.id)}`,
  card: (p) => `A card in replies, ${quote(p.title ?? p.id)}`,
  command: (p) => `A command, /${p.name ?? p.id}`,
  template: (p) => `A saved prompt, ${quote(p.title ?? p.id)}`,
  badge: () => 'A word on Inbox rows',
  usage: (p) => `A usage meter, ${quote(p.title ?? p.id)}`,
  hook: () => 'Code that runs when something happens',
  tools: () => 'Tools your agents can call',
  'notify-action': (p) => `A key on notifications, ${quote(p.title ?? p.id)}`,
  share: (p) => `A place in the share sheet, ${quote(p.title ?? p.id)}`,
  look: (p) => `A theme, ${quote(p.title ?? p.id)}`,
};
function quote(s: string) {
  return `"${s}"`;
}
export const partWords = (p: PartInfo) => KIND[p.kind](p);

/** Its parts by device, computer then phone then Fold, each part once per device it names. */
export function partsByDevice(parts: PartInfo[]): { device: Device; parts: PartInfo[] }[] {
  const has = (p: PartInfo, d: Device) => !p.on?.length || p.on.includes('all' as On) || p.on.includes(d);
  return (['computer', 'phone', 'fold'] as Device[]).map((device) => ({ device, parts: parts.filter((p) => has(p, device)) })).filter((g) => g.parts.length);
}

/** One thing a held update adds (`permission:<key>` or `part:<kind>`), in words; with the new version's asks where
 *  they are known, so a new website is named. */
export function addWords(add: string, asked: Permissions | undefined, name: string): string {
  // The engine names a permission by its one-permission name (`net:<host>`, `threads:write`, `commands`, `logic`…,
  // ADDONS.md §11) and a part kind as `part:<kind>`; `permission:<key>` was this lane's own reading.
  if (!add.startsWith('part:') && !add.startsWith('permission:')) add = `permission:${add.split(':')[0]}`;
  const [what, k] = add.split(':');
  if (what === 'permission') {
    const l = asked ? grantLines(asked, name).find((g) => g.key === k) : undefined;
    return l ? `${l.title}: ${l.text}` : (PERM_TITLE[k as PermissionKey] ?? add);
  }
  if (what === 'part') return `${PART_KIND[k as PartKind] ?? k}.`;
  return add;
}
const PERM_TITLE: Record<PermissionKey, string> = { threads: 'Your threads', net: 'Websites', files: 'Files', commands: 'Run commands', notify: 'Show notifications', secrets: 'Secrets', events: 'Know when things happen', logic: 'Run code of its own' };
const PART_KIND: Record<PartKind, string> = { pane: 'A pane', card: 'A card in replies', command: 'A command', template: 'A saved prompt', badge: 'A word on Inbox rows', usage: 'A usage meter', hook: 'Code that runs when something happens', tools: 'Tools your agents can call', 'notify-action': 'A key on notifications', share: 'A place in the share sheet', look: 'A theme' };

/** A part of these kinds runs only with logic; an imported add-on's are off until she grants more. */
export const LOGIC_KINDS: PartKind[] = ['badge', 'usage', 'hook', 'tools', 'notify-action'];

export const WAD = {
  tab: 'Add-ons',
  // Round 19's join: add-ons don't sync between linked computers yet (ADDONS.md §11).
  line: 'Panes, commands, cards and more that you or your agents add to Lumen. They run on this computer and show on every device you pair with it. Your other computers keep their own.',
  find: [
    ['Add-ons', 'addons add-ons plugins extensions'],
    ['Import an add-on', 'import file lumen-addon'],
    ['Examples', 'examples gallery add'],
  ] as [string, string][],

  // the list
  yours: 'Your add-ons',
  examples: 'Examples',
  examplesLine: 'Small add-ons Lumen comes with. Adding one asks you first, as any add-on does.',
  none: 'No add-ons yet',
  noneLine: 'Ask an agent to make one, add an example below, or import a file someone gave you.',
  importKey: 'Import a file…',
  addKey: 'Add…',
  added: 'Added',
  open: (name: string) => `Open ${name}`,
  onHere: (name: string) => `${name} on this device`,
  off: 'Off',
  offHere: 'Off on this device',
  needs: (k: number) => n(k, 'update waits for you', 'updates wait for you'),
  updateWaits: 'An update waits',
  version: (v: string) => `Version ${v}`,
  by: (a: string) => `by ${a}`,
  partsCount: (k: number) => n(k, 'part', 'parts'),
  screensOnly: 'Screens only',

  // the page
  pageLead: (o: Origin) => ORIGIN[o].label,
  onEvery: 'On for every device',
  onEveryLine: 'Off turns it off on every device. Below, each device can also be turned off on its own.',
  devicesHead: 'Devices',
  thisDevice: 'This device',
  otherDevice: 'A paired device',
  whatHead: 'What it adds',
  noneHere: 'Nothing on this device.',
  inactive: 'Off',
  permsHead: 'Permissions',
  permsNone: 'It asks for no permissions. It can only show its own screens.',
  asked: 'Asked for',
  granted: 'Granted',
  grant: 'Grant',
  grantName: (t: string) => `Grant: ${t}`,
  revoke: 'Revoke',
  revokeName: (t: string) => `Revoke: ${t}`,
  granted1: (t: string, name: string) => `${name} can now ${t.charAt(0).toLowerCase()}${t.slice(1)}.`,
  revoked1: (t: string, name: string) => `${name} can no longer ${t.charAt(0).toLowerCase()}${t.slice(1)}.`,
  logicLine: 'It runs code of its own on this computer, sealed off from your files, programs and the internet. It reaches only what is granted here.',
  noLogic: 'It runs no code of its own. Its screens only show what is granted here.',
  secretsHead: 'Secrets',
  secretsLine: 'Typed here, kept on this computer, and never shown again. It can use them only in its requests to the websites it may reach.',
  secretSet: 'Set',
  secretNotSet: 'Not set',
  secretPh: 'Type the value',
  secretSave: 'Save',
  secretReplace: 'Replace',
  secretSaved: (s: string) => `${s} is saved.`,
  secretShow: 'Show while typing',
  secretHide: 'Hide',
  secretWhy: 'Type a value first',
  creditsHead: 'Credits',
  aboutHead: 'About it',
  licence: 'Licence',
  author: 'Made by',
  versionL: 'Version',
  exportKey: 'Export a file',
  exported: (f: string) => `Saved ${f}. Its secrets are not in it.`,
  exportLine: 'A file to give someone. It leaves out its secrets, and it comes to them as screens only.',
  removeKey: 'Remove',
  removeAsk: (name: string) => `Remove ${name}?`,
  removeText: 'Its panes, commands and everything it keeps go from every device. Its secrets are deleted.',
  removed: (name: string) => `Removed ${name}.`,
  turnedOn: (name: string) => `${name} is on.`,
  turnedOff: (name: string) => `${name} is off.`,

  // a held update
  heldHead: (v: string) => `Version ${v} waits for you`,
  heldLine: 'It asks for more than the version you have. That version keeps running until you allow this one.',
  heldAdds: 'It adds',
  heldAllow: 'Allow the update',
  heldNotNow: 'Keep this version',
  heldAllowed: (name: string, v: string) => `${name} is now version ${v}.`,

  // the install card and the import page
  cardLabel: (who: string, name: string) => `${who} made an add-on: ${name}`,
  cardUpdate: (who: string, name: string, v: string) => `${who} updated ${name} to version ${v}`,
  cardAgent: 'An agent',
  allow: 'Allow',
  fileRead: 'Read',
  fileChange: 'Change',
  fileIn: 'in',
  everyProject: 'every project',
  keepLooksAsk: 'Also remove the themes it added',
  keepLooksLine: 'Left unticked, they stay in Settings, Appearance as yours.',
  allowWith: (k: number) => (k ? `Allow with ${n(k, 'permission', 'permissions')}` : 'Allow'),
  notNow: 'Not now',
  nothingRuns: 'Nothing of it runs until you allow it.',
  pickLine: "Untick what you don't want to give it. You can change this later in Settings, Add-ons.",
  allowed: (name: string) => `${name} is added.`,
  notNowDone: (name: string) => `${name} was not added.`,
  answeredAllow: (name: string) => `You added ${name}.`,
  answeredNo: (name: string) => `You didn't add ${name}.`,
  importTitle: (name: string) => `Import ${name}?`,
  importLead: 'From a file',
  importLine: 'It comes as screens only. What it asks for below stays off until you grant it on its page, one at a time.',
  importAsks: 'It will ask for',
  importKey2: 'Import',
  imported: (name: string) => `Imported ${name}. Its screens only, for now.`,
  addFailed: 'It could not be added:',
  importBad: (k: number) => `This file can't be imported. ${n(k, 'problem', 'problems')}:`,
  notAFile: 'This is not a Lumen add-on file.',
  addExample: (name: string) => `Add ${name}?`,

  // caps (ADDONS.md §1.9), checked before a file is sent
  capBundle: 'It is bigger than 5 MB, the most an add-on may be.',
  capFile: (p: string) => `${p} is bigger than 2 MB, the most one file may be.`,
  capFiles: (k: number) => `It has ${k} files, and an add-on may have at most 200.`,
  capCount: 'You have 50 add-ons, the most Lumen keeps. Remove one first.',

  // guests
  guest: "Add-ons are the owner's. They don't show to a guest.",
};
