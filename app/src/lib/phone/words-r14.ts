// Round 14, lane r14-phone (docs/reports/R14-PHONE.md): the words of the phone's and the Fold's new parts. A module of
// its own, loaded with them. The same rules as words.ts.
import { n0, plural } from '../words';

export const W14 = {
  // 23: Machines that scale to 20
  findMachine: 'Find a machine',
  machinesShown: (shown: number, all: number) => (shown === all ? plural(all, 'machine', 'machines') : `${n0(shown)} of ${n0(all)} machines`),
  working: 'Working',
  online: 'Online',
  offline: 'Offline',
  agentWorking: (name: string) => `${name} working`,
  agents: (n: number) => plural(n, 'agent', 'agents'),
  stillRead: 'its threads can still be read',
  more: (n: number) => `Show ${n0(n)} more`,
  fewer: 'Show fewer',
  noMatch: (q: string) => `No machine called "${q}"`,
  // 19: Settings as an index
  findSettings: 'Search settings',
  agentsState: { toSignIn: (n: number) => `${n0(n)} to sign in`, ready: (n: number) => `${n0(n)} ready` },
  noSettings: (q: string) => `Nothing in Settings matches "${q}"`,
  // 24: the Fold's place strip
  places: 'Places',
  // A row's unread mark, for a screen reader.
  unread: 'Unread',
  // 27: New thread's pickers
  project: 'Project',
  agent: 'Agent',
  runsIn: 'Where it runs',
  folderShort: 'Its folder',
  worktreeShort: 'A worktree',
  pickerOf: (what: string, chosen: string) => `${what}: ${chosen}`,
};
