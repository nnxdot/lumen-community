// Round 23 settings, lane devices: the words of the redrawn Devices, Account and Cloud panes (r23-settings/index.html)
// and polish 8, 9, 10 and 18 (polish.html). The same rules as words.ts. Loaded with those panes only.
import { APP } from '../app-name.svelte';

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export const WD23 = {
  // ---- Devices: this computer ----
  thisComputer: 'This computer',
  nameLine: 'What your other devices call it',
  rename: 'Rename',
  renameTitle: 'Rename this computer',
  onNetwork: 'On this network',
  onNetworkOn: (n: number) => (n ? `Phones here reach it directly · ${plural(n, 'address', 'addresses')}` : 'Phones here can reach it directly'),
  get onNetworkOff() {
    return `Off. ${APP.name} listens on this computer only. Paired devices stay paired.`;
  },
  addresses: 'Its addresses on this network',
  keepAwake: 'Keep awake while agents work',
  keepAwakeLine: 'The screen can still turn off',

  // ---- Polish 9: the route ----
  away: 'Away from home',
  yourPhone: 'Your phone',
  lumensRelay: "Lumen's relay",
  ownRelay: 'Your relay',
  ownRelayIn: 'your relay',
  noRelay: 'No relay',
  pqRoute: 'Post-quantum, end to end',
  sealed: "The relay passes sealed data it can't read.",
  routeOk: (via: string) => `Through ${via}`,
  routePq: (via: string) => `Through ${via}, post-quantum`,
  brokenNone: 'No relay is set, so a phone reaches this computer only on this network.',
  brokenOff: '"On this network" is off, so nothing reaches this computer from outside.',
  brokenSignedOut: "Lumen's relay comes on when you sign in to your account.",
  brokenWaiting: (why: string) => `${why}. Lumen keeps trying.`,
  brokenConnecting: 'Connecting to the relay…',
  routeOf: (from: string, via: string, to: string, state: string) => `${from}, ${via}, ${to}: ${state}`,
  routeWorks: 'works',
  routeBreaks: (at: string) => `breaks at ${at}`,
  relayMenu: 'Which relay',
  useLumens: "Lumen's relay",
  useOwn: 'A relay of your own…',
  useNone: 'No relay',
  signInForRelay: 'Sign in for Lumen\'s relay',
  turnOnNetwork: 'Turn on',
  turnOnLumens: "Use Lumen's relay",
  newRelayAddress: 'New relay address…',

  // ---- Polish 10: pairing ----
  pairHead: 'Pair a phone',
  pairSteps: ['Open Lumen on your phone.', 'Press Scan the code.', 'Point it here.'],
  showCode: 'Show the code',
  pairStandIn: 'The code shows here when you press Show the code',

  // ---- Polish 8: the device cards ----
  yours: (n: number) => `Your phones and computers · ${n}`,
  thisDevice: 'This device',
  connected: 'Connected',
  connecting: 'Connecting',
  unreachable: "Can't be reached",
  seen: (a: string) => (a === 'now' ? 'Seen just now' : /^[\d.]+[a-z]+$/.test(a) ? `Seen ${a} ago` : `Seen on ${a}`),
  neverSeen: 'Not seen yet',
  sameNetwork: 'Directly',
  throughRelay: 'Through the relay',
  pq: 'post-quantum',
  pqNot: 'Not post-quantum yet',
  pqRefused: 'Refused a classic connection',
  getsPushes: 'Gets pushes',
  keepsAwake: 'Keeps awake while agents work',
  nAddresses: (n: number) => plural(n, 'address', 'addresses'),
  more: (name: string) => `More for ${name}`,
  renameDevice: 'Rename',
  addThere: 'Add a project there…',
  remove: 'Remove…',
  leave: 'Leave this set…',
  noDevices: 'No phone paired yet',
  noDevicesLine: 'Pair one above. It shows here with when it was last seen.',
  join: "Join another computer's set…",
  joinLine: 'Paste the link it shows. A server with no screen joins with',
  joinCmd: 'lumen-engine join',
  inSet: 'In a set with other computers. To join another, leave this one first.',

  // ---- Guests ----
  guests: 'Guests',
  noGuests: 'No guests',
  guestsLine: "Someone else's phone, for this computer's threads only. A guest never sees your other computers.",
  guestCode: 'Show a guest code',

  // ---- On a phone ----
  computerOf: 'The computer it steers',

  // ---- Account ----
  lumenAccount: 'Lumen account',
  signedInWith: (login: string) => `Signed in with GitHub as ${login}`,
  accountLine: "It finds your computers from a new device. It never pairs anything by itself, and the service can't read your list.",
  inList: 'This computer in your list',
  inListLine: 'Your other devices find it when you sign in there',
  relayRow: "Lumen's relay",
  relayIncluded: 'Included with your account',
  relayNotIncluded: 'Comes with Lumen Pro, not out yet',
  relayNotBuilt: 'Not in this build',
  relayOnChip: 'On',
  relayOffChip: 'Off',
  computers: (n: number) => `Your computers · ${n}`,
  githubHead: 'GitHub for agents',

  // ---- Cloud ----
  machinesHead: 'Your machines',
  newServer: 'New server…',
  refresh: 'Look again',
  providersHead: 'Providers',
  addToken: 'Add a token…',
  newToken: 'New token…',
  removeToken: 'Remove',
  tokenKept: "Token kept in this computer's keychain",
  noToken: 'No token',
  signInMs: 'Sign in with Microsoft',
  signOut: 'Sign out',
  power: (name: string) => `Power for ${name}`,
  lumenOn: 'Lumen is on it',
  noLumen: 'No Lumen',
  setUp: 'Set up Lumen…',
  perMonth: (m: string) => `${m} a month`,
  noMachines: 'No machines yet',
  noMachinesLine: 'A new one takes about five minutes to set itself up.',
  upkeep: 'A server installs security updates by itself, and restarts for them when nothing has run for half an hour. Lumen never sees your bill or your token.',
};
