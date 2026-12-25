// The words of push (docs/PUSH.md): the phone's "Notify me when Lumen is closed" and the computer's list of the
// devices that get pushes. The pushed notices themselves are worded by the shell (src-tauri/src/words.rs), as the
// in-app ones are.
import type { PushProblem } from './protocol/types';
import { APP } from './app-name.svelte';

export const WPU = {
  get runningNote() {
    return `On this phone, notices come while ${APP.name} is running. Below is what happens when it is closed.`;
  },
  get phoneHead() {
    return `When ${APP.name} is closed`;
  },
  closedSwitch: 'Notify me when Lumen is closed',
  get on() {
    return `Your computer tells this phone when an agent needs you, even with ${APP.name} closed. Each notice is encrypted for this phone, so the relay and the push service can't read it.`;
  },
  get onNoRelay() {
    return `But your computer has no relay set, so nothing can reach this phone while ${APP.name} is closed. Set a relay on the computer, in Devices.`;
  },
  onOldEngine: 'But the computer runs an older Lumen that cannot notify a phone with the app closed.',
  off: 'No pushes come to this phone. Stay connected, below, still tells you, and on Android it is always on.',
  notBuilt: 'Push is not set up in this build. Stay connected, below, tells you without it, and on Android it is always on.',
  get systemOff() {
    return `Android has notifications turned off for ${APP.name}, so none can come with the app closed. Turn them on in Android's settings for this app.`;
  },
  stateWord: { on: 'On', off: 'Off', 'not-built': 'Unavailable', 'system-off': 'Turned off by the system' } as const,

  devicesHead: 'Notices with the app closed',
  devicesText: 'A phone with "Notify me when Lumen is closed" turned on gets a push from this computer when an agent here needs you, and another that takes the notice down once it is answered. Each push is encrypted for its phone.',
  gets: (name: string) => `${name} gets pushes`,
  lastAt: (when: string) => `the last one ${when} ago`,
  /** The same, as a row's own line (round 7, Settings' Devices). */
  lastLine: (when: string) => `The last one ${when} ago`,
  noneYet: 'No device gets pushes yet.',
  get needsRelay() {
    return `Pushes go through a relay. Set one above to reach the phones that turned them on while ${APP.name} is closed.`;
  },
  problem: {
    'no-relay': 'No relay is set, so no push can go.',
    'relay-has-no-push': 'The relay set here does not send pushes.',
    unreachable: 'The last push could not reach the relay or the push service. Lumen tries again with the next notice.',
    limited: 'The relay held some pushes back because this computer sent more than it takes in an hour.',
    refused: 'The relay refused the last push.',
  } satisfies Record<PushProblem, string>,
  removedDevice: 'A device no longer paired',
};
