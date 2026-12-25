// Round 9's first-open lane (docs/reports/R9-FIRSTRUN.md): how a computer is reached, a computer that can't be,
// one that is held, the phone's Machines cards and its first open. A module of its own: it loads with those pages
// and the thread's notice, never in a computer's first page. The same rules as words.ts.
import type { Held } from './protocol/types';
import type { Route } from './phone/route.svelte';
import { n0, plural } from './words';
import { APP } from './app-name.svelte';

const DAY = 24 * 60 * 60 * 1000;
const hm = (t: number) => new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }).format(t);
const dm = (t: number) => new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short' }).format(t);
/** "since 10:31" today, "since 23 Nov" before. */
const since = (t: number, now: number) => `since ${now - t < DAY && new Date(t).getDate() === new Date(now).getDate() ? hm(t) : dm(t)}`;

export const WR = {
  // a thread on a computer that can't be reached (p4)
  farTitle: (name: string, at: number | undefined, now: number) => (at ? `${name} can't be reached ${since(at, now)}` : `${name} can't be reached right now`),
  // Round 9 (lane offline, REMOTE.md): what is sent meanwhile waits in the outbox.
  farText: 'Its threads show as they were. What you send waits and goes when it is back.',
  farDevices: 'Devices',
  sendBack: (name: string) => `Send comes back when ${name} does. What you write here stays.`,

  // the phone's Machines page (more-polish panel 3)
  online: 'Online',
  offline: 'Offline',
  held: 'Held',
  route: { network: 'on the same network', tailscale: 'over Tailscale', relay: 'through the relay' } as Record<Route, string>,
  pairedHere: 'this phone is paired with it',
  through: (name: string) => `through ${name}`,
  linkRelay: 'through the relay',
  lastSeen: (age: string) => (age === 'now' ? 'last seen just now' : /^[\d.]+[a-z]+$/.test(age) ? `last seen ${age} ago` : `last seen on ${age}`),
  agentsReady: (n: number) => (n ? `${plural(n, 'agent', 'agents')} ready` : 'No agent ready'),
  agentsReadyFew: (names: string[]) => (names.length === 1 ? `${names[0]} ready` : `${names.length} agents ready`),
  working: (n: number) => `${n0(n)} working`,
  botWorking: (name: string) => `${name} working`,
  offlineStill: 'Its threads can still be read. Nothing can be sent until it is back.',
  demoMachine: 'The demo',
  failedSchedules: (n: number) => `${n0(n)} failed`,
  lumen: 'Lumen',

  // a held engine (CONNECT-33)
  heldTitle: (name: string) => `${name} is held`,
  heldPart: {
    set: "It can't read the list of your devices and computers, so it keeps it as it is rather than start a new one. Linking and joining wait until it can.",
    key: "It can't read its own key, so it keeps it as it is rather than make a new one. Linking and joining wait until it can.",
    certificate: "It can't read the certificate phones check, so it keeps it as it is rather than make a new one. Phones can't reach it until it can.",
  } as Record<Held['part'], string>,
  heldDo: (name: string) => `On ${name}, make sure its data folder belongs to you, then quit Lumen there and open it again.`,
  heldFile: (h: Held) => `${h.file}: ${h.why}`,
  get heldShort() {
    return `Quit ${APP.name} and open it again.`;
  },

  // Can't reach, on a phone and the Fold (polish10-phone p8)
  cantReachLead: (m: string) => `This phone can't reach ${m} right now, so what it shows isn't live.`,
  mostLikely: 'Most likely',
  notAnswering: 'Not answering',
  triesBySelf: 'Lumen tries again by itself while this page is open.',

  // Connect, on a phone (polish10-phone p6)
  get connectLead() {
    return `${APP.name} on this phone steers the agents on your computer. To pair it:`;
  },
  connectSteps: ['Open Lumen on your computer.', 'Go to Settings, then Devices.'],
  connectStep3: ['Press ', 'Pair a phone', ', then ', 'Scan the code', ' here.'],
  cardTitle: 'Pair a phone',
  cardText: 'Scan the code with Lumen',
  cardCaption: 'What your computer shows',

  // the first open (polish10-computer p8)
  listEmpty: ['Your threads show here', 'A thread waits here when its agent asks you something, replies or fails.'],
  step1: 'Add a project',
  step1Text: 'A folder on this computer. In a thread an agent works there, and asks first about anything its access does not allow.',
  step1Phone: (computer: string) => `A folder on ${computer || 'the computer'}. Add one there, in Lumen. An agent works in it and asks first about anything its access does not allow.`,
  step2: 'Sign in an agent',
  step2Text: 'Lumen found these on this computer.',
  step2Phone: (computer: string) => `Lumen found these on ${computer || 'the computer'}.`,
  step2None: 'No coding agent was found. Install Claude Code or Codex, then check again.',
  runThen: 'run it in a terminal, then',
  step3: 'Start a thread',
  step3Text: 'Pick an agent and say what you want done. What it asks waits in Needs you.',
  or: 'or',
  demoNote: 'made-up commands, no file changed',
  stepDone: 'Done',
};
