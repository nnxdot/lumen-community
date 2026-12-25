// The words of updates (docs/UPDATES.md): Settings, About's Updates, the sidebar's line, the restart question.
import { APP } from './app-name.svelte';
const build = (version: string, b: number) => (b ? `${version} build ${b}` : `${version}, a build of its own`);
const mb = (bytes: number) => `${Math.max(1, Math.round(bytes / 1e6))} MB`;

export const WU = {
  head: 'Updates',
  build,
  thisIs: (version: string, b: number) => `This is ${APP.name} ${build(version, b)}.`,
  notSetUp: 'Updates are not set up in this build',
  notSetUpText: 'It was built without the key that signs updates, or without the address they come from. Install a new build by hand.',
  get cannot() {
    return `This copy of ${APP.name} cannot update itself`;
  },
  cannotText: 'It was not installed in a way that can update, such as an AppImage, a .deb, a Mac app in Applications or the Windows installer. Install a new build by hand.',
  auto: 'Update Lumen by itself',
  autoText: 'Looks for an update when it starts and about every six hours, and downloads it. It is installed only when you restart.',
  autoEngine: 'Looks for an update when it starts and about every six hours, and puts it in place when no agent is working.',
  first: 'Get updates first',
  firstText: 'Takes a new build while it is still going out to a few computers, before everyone. Off by default.',
  checkNow: 'Check now',
  checkOn: (name: string) => `Check for updates on ${name}`,
  offline: 'Offline',
  buildAvailable: (build: number) => `Build ${build} available`,
  checkFailed: 'Check failed',
  requested: 'Check requested · awaiting result',
  remoteUpdate: 'Update & restart',
  updateOn: (name: string) => `Update and restart Lumen on ${name} when idle`,
  awaiting: 'Update requested · awaiting download',
  confirming: (build: number) => `Waiting for the computer to confirm Build ${build}…`,
  unconfirmed: (build: number) => `Build ${build} not confirmed. Check the computer again.`,
  confirmed: (build: number) => `Running Build ${build}`,
  checking: 'Looking for an update…',
  get upToDate() {
    return `${APP.name} is up to date.`;
  },
  checked: (ago: string) => `Last looked ${ago}.`,
  neverChecked: 'Not looked yet.',
  staged: (share: number) => `A newer build is going out to ${share}% of computers first. This one gets it when its turn comes, or now with Get updates first.`,
  available: (version: string, b: number, size: number) => `${build(version, b)} is out. The download is ${mb(size)}.`,
  availableStaged: 'It is still going out to a few computers first.',
  download: 'Download',
  downloading: (version: string, b: number) => `Downloading ${build(version, b)}…`,
  ready: (version: string, b: number) => `${build(version, b)} is ready.`,
  get readyText() {
    return `It is installed when ${APP.name} restarts. Restarting stops the engine with it, so a turn that is working stops too.`;
  },
  restart: 'Restart to update',
  install: 'Install now',
  installEngine: (version: string, b: number) => `${build(version, b)} is downloaded and checked. It goes in when no agent is working.`,
  get installing() {
    return `Installing; ${APP.name} restarts in a moment.`;
  },
  installingEngine: 'Putting the new build in place; the engine restarts in a moment.',
  failed: 'The update did not go through',
  tryAgain: 'Try again',
  whatChanged: 'What changed',
  updatedTo: (version: string, b: number, from: number) => `Updated to ${build(version, b)} from build ${from}.`,
  gotIt: 'Got it',
  wentBack: (from: number, to: number) => `Build ${from} stopped twice in its first minutes, so Lumen went back to build ${to}. Lumen won't install build ${from} again, but it will install the next build.`,
  waiting: 'Restarts when every turn has ended.',
  dontWait: 'Do not wait',
  // The question before a restart with turns working.
  askTitle: (n: number) => (n === 1 ? 'An agent is working' : `${n} agents are working`),
  // Round 9 (lane undo): where the engine keeps its agents through a restart (PROTOCOL-2.md).
  askKeeps: (n: number) =>
    `Lumen restarts to update. ${n === 1 ? 'The agent at work carries on through it, and its thread picks up where it was' : 'The agents at work carry on through it, and their threads pick up where they were'}.`,
  askText: (n: number) =>
    `Restarting to update stops the engine, and ${n === 1 ? 'that turn stops' : 'those turns stop'} where ${n === 1 ? 'it is' : 'they are'}. Every thread stays, and you can send it on after the update. Or ${APP.name} can restart once every turn has ended.`,
  whenDone: 'Restart when they finish',
  now: 'Restart now',
  cancel: 'Cancel',
  // The sidebar's line.
  stripReady: (b: number) => `Build ${b} is ready`,
  stripChanged: (b: number) => `Updated to build ${b}`,
  stripBack: (b: number) => `Went back to build ${b}`,
  // A phone shows the computer's state; its own app is updated on the phone (round 15 join: a test build from the
  // link has no store, so the words promise none).
  phoneHead: (computer: string) => `Lumen on ${computer}`,
  phoneReady: (computer: string) => `It goes in when Lumen restarts on ${computer}.`,
  phoneEngineReady: 'It goes in by itself when no agent is working.',
  phoneOwn: "This phone's own app isn't updated from here. Install a newer version of Lumen on the phone.",
  phoneSettings: 'These settings are changed on the computer itself.',
  engineHead: 'Lumen engine',
  lone: 'A Lumen engine running on its own, such as on a server, updates itself.',
};
