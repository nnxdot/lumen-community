// Round 23 settings, lane rest: every new word of Tools, Projects, Keys, Import and About as the drawings
// (r23-settings/index.html and polish.html 17, 19, 20, 21, 22) have them. Plain, short, the app's own voice.
import type { McpServerState } from '../../protocol/types';

const n0 = (n: number) => new Intl.NumberFormat('en-GB').format(n);

export const WRS = {
  // ---------- Tools (index.html "tools"; polish 17) ----------
  mayHead: 'Agent permissions',
  useLumen: 'Read and start conversations',
  useLumenLine: 'Agents can read other threads and start helpers at their own access level.',
  useLumenOff: 'Agents can still ask questions and request private input.',
  reachLine: 'Agents can read and send messages or start work on those computers.',
  bots: 'Bots',
  botsLine: 'Each bot has its own reach in its settings',
  botsKey: 'Bots…',
  mayNote: "Every call is held to the thread's access level. Each thread can change this in its own menu.",
  serversNote: "Each agent gets them for one run, in its own way. Lumen never writes an agent's own settings.",
  /** A server's state line (polish 17): started, how many tools, where. */
  started: 'Started',
  tools: (n: number) => (n === 1 ? '1 tool' : `${n0(n)} tools`),
  notYet: 'Not asked yet',
  offLine: 'Off. No agent gets it',
  checking: 'Asking it now…',
  didntStart: (why: McpServerState['why']) =>
    why === 'sign-in' ? "Didn't start: its sign-in was refused" : why === 'no-start' ? "Didn't start: its program wasn't found" : why === 'timeout' ? "Didn't start: no answer in time" : "Didn't start: no answer Lumen can read",
  /** The action beside a server that didn't start. */
  signIn: 'Sign in…',
  fixIt: 'Edit…',
  tryAgain: 'Try again',
  everyProject: 'every project',
  onlyIn: (name: string) => `${name} only`,
  projects: (n: number) => (n === 1 ? '1 project' : `${n} projects`),
  getsIt: (names: string) => `Given to ${names}`,
  getsNone: 'No agent here takes it',

  // ---------- Projects (index.html "projects"; polish 19) ----------
  addProject: 'Add project',
  filterDevices: 'Filter projects by device',
  allDevices: 'All',
  search: 'Search',
  searchProjects: 'Search projects by name, folder or branch',
  clearSearch: 'Clear search',
  sortProjects: 'Sort within devices',
  sorts: { custom: 'Custom order', recent: 'Recently active', name: 'Name A–Z', count: 'Most threads' },
  reorder: 'Reorder projects',
  finish: 'Done',
  offline: 'Offline',
  unknownDevice: 'Unknown computer',
  noMatch: 'No matching projects',
  noProjectsOn: (name: string) => `No projects on ${name}`,
  showAll: 'Show all devices',
  addHere: 'A folder on this computer',
  addHereLine: 'Pick one that is already here',
  addClone: 'A clone',
  addCloneLine: 'Copy a repository from GitHub or an address',
  addNew: 'A new folder',
  addNewLine: 'Start with an empty one',
  help: 'Drag to reorder. Removing one takes it off this list; no file is touched.',
  helpPhone: 'Removing one takes it off this list; no file is touched.',
  working: (n: number) => `${n} working`,
  week2: (name: string, n: number) => `${name}: ${n === 0 ? 'no threads' : n === 1 ? '1 thread' : `${n} threads`} in the last two weeks`,

  // ---------- Keys (index.html "keys"; polish 20) ----------
  find: 'Find a key or an action',
  findLabel: 'Find a key',
  noneFound: (q: string) => `No key does "${q}".`,
  mention: 'A file, a model or a project',

  // ---------- Import (index.html "import"; polish 21) ----------
  importAll: 'Import all',
  importAllDone: 'Every source is up to date.',
  importNew: (n: number) => `Import ${n0(n)}`,
  importKey: 'Import…',
  upToDate: 'Up to date',
  never: 'never brought in',
  allIn: 'all brought in',
  newSince: (n: number, when: string) => `${n0(n)} new since ${when}`,
  brought: (when: string) => `brought in ${when}`,
  queued: 'Waiting for the one before',
  readOnly: 'Lumen only reads them. Nothing in those apps changes, and importing again adds only what is new.',

  // ---------- About (index.html "about"; polish 22) ----------
  copyDetails: 'Copy details',
  newIn: 'New in this build',
  computerLine: (system: string, running: string, agents: number) =>
    [system, running, agents === 1 ? '1 agent found' : `${agents} agents found`].filter(Boolean).join(' · '),
  website: 'Website',
};
