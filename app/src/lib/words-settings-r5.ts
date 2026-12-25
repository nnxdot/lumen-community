// Round 5, lane p6 (POLISH.md 66, 67, 68): the words of Settings' Agents, Projects, Devices and About as cards. A
// module of its own, loaded with Settings, never in the first page. The same rules as words.ts.
import { n0, plural } from './words';
import { APP } from './app-name.svelte';

export const WR = {
  // the keys
  closeTip: 'Close|Esc',
  // Agents (66)
  version: (v: string) => `version ${v}`,
  notOnThis: 'Not on this computer',
  leftIn: (pct: number, win?: string) => `${n0(pct)}% left${win ? ` ${win}` : ''}`,
  windows: { '5h': '5 hours', week: 'this week', month: 'this month' } as Record<string, string>,
  moreModels: (n: number) => `+${n0(n)} more`,
  fewerModels: 'Fewer',
  allModels: (agent: string) => `All of ${agent}'s models`,
  model: 'Model',
  effort: 'Effort',
  // Projects (67)
  projectsHelp: 'Drag to reorder. Removing a project takes it off this list; no file is touched.',
  projectsHelpPhone: 'Removing a project takes it off this list; no file is touched.',
  grip: (name: string) => `Move ${name}`,
  gripTip: 'Drag, or the arrow keys',
  moved: (name: string, at: number, of: number) => `${name} moved to ${n0(at)} of ${n0(of)}.`,
  picked: (name: string) => `${name} picked up. Arrow keys move it, Space or Enter puts it down, Esc puts it back.`,
  dropped: (name: string, at: number, of: number) => `${name} put down at ${n0(at)} of ${n0(of)}.`,
  putBack: (name: string) => `${name} put back.`,
  threads: (n: number) => (n ? plural(n, 'thread', 'threads') : 'No threads yet'),
  memoryOn: (n: number) => `Memory on, ${plural(n, 'note', 'notes')}`,
  memoryOnly: 'Memory on',
  memoryOff: 'Memory off',
  newThread: 'New thread',
  newThreadIn: (name: string) => `New thread in ${name}`,
  more: (name: string) => `More for ${name}`,
  rename: 'Rename',
  iconColour: 'Icon and colour',
  memory: 'Memory',
  openFolder: 'Open its folder',
  folderGone: "That folder couldn't be opened.",
  removeList: 'Remove from the list',
  // Devices (67)
  pairHead: 'Pair a phone',
  pairText: 'Scan the code with Lumen on your phone to answer requests and questions away from the desk.',
  pairStartText: 'Make a code, then scan it with Lumen on your phone. Making one lets phones on this network reach this computer.',
  makeCode: 'Make a code',
  copyLink: 'Copy the link',
  newCode: 'New code',
  stopCode: 'Cancel the code',
  lasts: (t: string, mins: number | null) => `The code works once, until ${t}${mins !== null && mins > 0 ? `, ${plural(mins, 'minute', 'minutes')} from now` : ''}.`,
  onNetwork: 'On this network',
  onNetworkAt: (name: string, at: string) => `Phones on the same network reach ${name} at ${at}`,
  onNetworkOnNoAddr: 'Phones on the same network can reach this computer',
  get onNetworkOff() {
    return `Off: ${APP.name} listens on this computer only. Paired devices stay paired.`;
  },
  away: 'Away from home',
  awayNone: 'No relay is set, so a phone reaches this computer only on this network',
  setRelay: 'Set a relay',
  change: 'Change',
  relayAt: (a: string, state: string) => `${a}: ${state}`,
  cancel: 'Cancel',
  noDevice: 'No device paired yet',
  noDeviceText: 'Paired phones show here, each with Remove.',
  pairedDevices: (n: number) => plural(n, 'paired device', 'paired devices'),
  // About (68)
  tagline: 'Every coding agent, one app, on every device you own.',
  built: (day: string) => `preview · built ${day}`,
  thisComputer: 'This computer',
  running: (d: string) => `Running for ${d}`,
  engineWord: 'engine',
  appWord: 'app',
  /** "engine 0% CPU · 19 MB"; the CPU's share only from the second reading on. */
  cost: (who: string, cpu: number | null, bytes: number) => `${who} ${cpu === null ? '' : `${cpu < 1 && cpu > 0 ? 'under 1' : n0(Math.round(cpu))}% CPU · `}${n0(Math.max(1, Math.round(bytes / 1048576)))} MB`,
  agentsFound: (n: number) => plural(n, 'agent found', 'agents found'),
  costTip: 'Read every 3 seconds while About is open, and never otherwise. The app is the window\'s own program; the web view\'s helpers are not counted.',
  open: 'Open',
  logs: 'Logs',
  dataFolder: 'Data folder',
  beside: 'Installs beside Lumen and never touches it',
};

/** "7 minutes", "3 hours 2 minutes", "2 days 4 hours": how long something has run, in its two largest units. */
export function duration(ms: number): string {
  const m = Math.max(0, Math.floor(ms / 60000));
  if (m < 1) return 'under a minute';
  const d = Math.floor(m / 1440),
    h = Math.floor((m % 1440) / 60),
    mm = m % 60;
  if (d) return h ? `${plural(d, 'day', 'days')} ${plural(h, 'hour', 'hours')}` : plural(d, 'day', 'days');
  if (h) return mm ? `${plural(h, 'hour', 'hours')} ${plural(mm, 'minute', 'minutes')}` : plural(h, 'hour', 'hours');
  return plural(mm, 'minute', 'minutes');
}
