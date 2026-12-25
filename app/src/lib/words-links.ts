// The words of round 9's lane push in the page: a place a link opened, and Stay connected on Android (docs/NOTIFY.md).
// The notices themselves are worded by the shell (src-tauri/src/words.rs, words_push.rs).
import { APP } from './app-name.svelte';

export const WL = {
  // A link opened a place.
  pairHere: 'That link pairs a phone. Open it on the phone, or scan the code there.',
  pairedAlready: (m: string) => `This phone is paired with ${m}. To pair it with another computer, forget ${m} in Settings first.`,
  noThread: 'That thread is not on this computer, so the Inbox is open instead.',
  noProject: 'That project is not on this computer, so New thread starts in the first one.',

  // Stay connected (Settings, Notifications, on Android). Round 15: always on while paired, no switch.
  stayHead: 'Stay connected',
  get stayOn() {
    return `Always on with Android. ${APP.name} keeps its connection to your computer open while the app is closed and shows one quiet notice for it. You hear at once when an agent needs you. Android drops connections that apps don't hold open, so this has no switch.`;
  },
  stayUnpaired: 'Starts by itself once this phone is paired with a computer.',
  get stayNotices() {
    return `Android has notifications turned off for ${APP.name}, so ${APP.name} can't tell you anything while the app is closed. Turn them on in Android's settings for this app.`;
  },
  stayWord: { on: 'On', waiting: 'Starting', unpaired: 'Not paired yet', system: 'Turned off by the system' } as const,
  get battery() {
    return `Battery use is not Unrestricted for ${APP.name}, so Android may drop the connection while the phone sleeps, and you may not hear when an agent needs you.`;
  },
  batteryKey: 'Ask again',
  get batteryDone() {
    return `Battery use is Unrestricted for ${APP.name}.`;
  },
  noticesKey: 'Turn on notifications',
  // The list's one line, at most once a session, after she said no to Android's question.
  get lineBattery() {
    return `Battery use is not Unrestricted for ${APP.name}, so Android may drop the connection while the phone sleeps.`;
  },
  get lineNotices() {
    return `Notifications are off for ${APP.name}, so nothing reaches you with the app closed.`;
  },
  notNow: 'Not now',
  relayNote: "Away from home this goes through a relay. Lumen's relay comes with Lumen Pro, or you can set your own on the computer. On the same network or over Tailscale it needs no relay.",
};
