// Round 10 (lane r10-list): the words of the computer's window without a sidebar: the place strip in the list's
// title row, the filter row and its project picker, the list's foot, the machines list. In the first script only
// what the strip, the chips and the foot say; the menus' own words are in their components, loaded when they open.
import { n0, plural } from '../words';

export const WPL = {
  places: 'Places',
  bots: 'Bots',
  // What a place's count means, in its tooltip.
  unread: (n: number) => `${n} unread`,
  ready: (n: number) => `${n} ready for review`,
  looks: (n: number) => `${n} to look at`,
  allProjects: 'All projects',
  projectsKey: 'Choose a project',
  showingProject: (name: string) => `Showing ${name}`,
  filters: 'Filters',
  more: 'More',
  usage: 'Usage',
  usageTip: 'Usage: how much of each plan is left',
  moreAgents: (n: number) => `+${n}`,
  machines: 'Machines',
  allReachable: 'Every machine is reachable',
  offline: (n: number) => `${n} offline`,
  offlineTip: (n: number, of: number) => `${n} of ${plural(of, 'machine', 'machines')} offline`,
  thisComputerOnly: 'This computer',
  updateDot: 'An update is ready in Settings, About',
  everyThread: (n: number) => plural(n, 'thread', 'threads'),
  /** The machines menu (MachinesList.svelte). */
  machinesMenu: {
    title: 'Machines',
    find: 'Find a machine',
    working: 'Working',
    offline: 'Offline',
    online: 'Online',
    thisComputer: 'this computer',
    off: 'offline',
    more: (n: number) => `${n0(n)} more`,
    none: 'No machine has that name.',
    devices: 'Devices…',
    showThreads: (name: string) => `Show the threads on ${name}`,
  },
  /** The projects menu (ProjectsMenu.svelte). */
  projectsMenu: {
    find: 'Find a project',
    none: 'No project has that name.',
    menuOf: (name: string) => `Menu for ${name}`,
  },
};
