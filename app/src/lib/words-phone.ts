// The words of the phone, the Fold, pairing and Devices: the second half of the words module, kept in a file of its own so a computer's first script does not carry them. The same rules as words.ts.
import { n0, plural } from './words';
import { APP } from './app-name.svelte';

/** An age from time.ts as words: "6m ago", "just now", or "on 19 Oct" for a date. */
const ago = (a: string) => (a === 'now' ? 'just now' : /^[\d.]+[a-z]+$/.test(a) ? `${a} ago` : `on ${a}`);

export const WP = {
  // phone and Fold
  back: 'Back',
  previous: 'Previous',
  nextOne: 'Next',
  ofN: (k: number, n: number) => `${n0(k)} of ${n0(n)}`,
  filesChanged: 'Files changed',
  finishReview: 'Finish review',
  finishTitle: 'Finish your review',
  finishSend: (agent: string, n: number) => [n ? `Send ${plural(n, 'comment', 'comments')} to ${agent}` : `Send to ${agent}`, 'They go back as one message'],
  finishDone: ['Mark done', 'The thread moves to Done'],
  finishWhy: 'Add a comment first, or mark it done.',
  commentOn: (path: string, line: number) => `Comment on ${path}, line ${n0(line)}`,
  commentPick: 'Tap a line number in the diff to comment on that line.',
  allowWhat: (what: string) => `Allow ${what}`,
  allow: 'Allow',
  inbox2: 'Inbox',
  doneEmpty: ['Nothing done yet', 'Swipe a row right to mark it done.'],
  swipeDone: 'Done',
  swipeSnooze: 'Snooze',
  markAllRead: 'Mark all read',
  markAllDone: 'Mark everything done',
  allRead: 'Marked everything read.',
  allDone: 'Marked everything done.',
  copyLink: 'Copy link',
  nothingOpen: 'Nothing open.',
  machinesEmpty: ['No computers', 'Pair this phone with a computer to see it here.'],
  thisPhone: 'This phone',
  pairedWith: 'Paired with this phone',
  forget: 'Forget this computer',
  forgetAsk: 'Forget this computer?',
  forgetText: (m: string) => `This phone stops reaching ${m}. To use it again, pair again from Devices on ${m}.`,
  forgot: (m: string) => `Forgot ${m}.`,
  reachVia: (a: string) => `Reached at ${a}`,
  // pairing, on the phone
  connectTitle: 'Connect to a computer',
  get connectText() {
    return `${APP.name} on this phone steers the agents on your computer. On the computer, open Lumen, then Devices, then Pair a phone.`;
  },
  scanCode: 'Scan the code',
  // Round 21 (lane ios): over the camera on an iPhone or iPad, which has no Back.
  scanAim: 'Point the camera at the code on your computer.',
  scanCancel: 'Cancel',
  pasteLink: 'Paste the link',
  tryDemo: 'Try the demo',
  demoText: 'Made-up threads on this phone, with no computer and no network.',
  linkLabel: 'The pairing link',
  linkPlaceholder: 'lumen-community://pair?…',
  connect: 'Connect',
  connecting: (m?: string) => (m ? `Connecting to ${m}.` : 'Connecting.'),
  paired: (m: string) => `Paired with ${m}.`,
  pairError: {
    'bad-link': "That isn't a pairing link. Copy it again from Devices on the computer.",
    unreachable: "This phone couldn't reach the computer. Check that both are on the same network and that Lumen is open there.",
    'wrong-computer': "The computer that answered isn't the one the code is for. Make a new code on the computer and try again.",
    'code-used': 'That code was already used or has run out. Make a new one on the computer, in Devices, then Pair a phone.',
    get 'no-camera'() {
      return `${APP.name} can't use the camera. Allow it in the phone's settings, or paste the link instead.`;
    },
  } as Record<string, string>,
  pairFailed: "Pairing didn't work. Try again with a new code.",
  removedHere: 'The computer removed this phone. Pair again to use it.',
  demoOn: 'The demo',
  leaveDemo: 'Leave the demo',
  leaveDemoAsk: 'Leave the demo?',
  leaveDemoText: 'Its made-up threads go. Nothing was paired, so nothing is forgotten.',
  // a paired phone that cannot reach its computer
  cantReach: (m: string) => `Can't reach ${m}`,
  cantReachText: (m: string) => `This phone can't reach ${m} right now, so what it shows isn't live. Most likely:`,
  cantReachWhy: ["This phone isn't on the same network as the computer.", 'The computer is asleep.', 'Lumen is closed on the computer.'],
  tryAgain: 'Try again',
  tryingAgain: 'Trying again.',
  // devices, on the computer
  devices: 'Devices',
  devicesText: 'Phones paired with this computer steer its agents over the same network.',
  pairPhone: 'Pair a phone',
  pairSteps: 'On the phone, open Lumen and tap Scan the code. Or copy the link to the phone and paste it there.',
  pairWaiting: 'Waiting for the phone.',
  expires: (t: string) => `The code works once, until ${t}.`,
  copyPairLink: 'Copy the link',
  newCode: 'New code',
  cancelPairing: 'Cancel',
  pairingCancelled: 'The code was cancelled.',
  reachTitle: 'Devices on this network can reach this computer',
  get reachText() {
    return `When this is off, ${APP.name} listens on this computer only. Paired devices stay paired either way.`;
  },
  get reachWindows() {
    return `The first time this is on, Windows asks whether lumen-engine.exe, the part of ${APP.name} that runs your agents, may be reached on the network. Choose Allow.`;
  },
  reachOn: 'Devices on this network can reach this computer.',
  get reachOff() {
    return `Only this computer can reach ${APP.name} now.`;
  },
  reachAt: (a: string) => `At ${a}`,
  relayTitle: 'A relay, for a phone away from this network',
  relayText: "Away from this network, a paired phone can reach this computer through a relay. The relay only passes the encrypted connection along. It can't read anything in it: no word, code or key.",
  relayPlaceholder: 'relay.example',
  relayLabel: 'The relay\'s address',
  relayUse: 'Use it',
  relayStop: 'Stop using it',
  relayReach: {
    online: 'Reached. Phones paired from now on can use it.',
    connecting: 'Reaching the relay…',
    off: 'Not in use while devices cannot reach this computer.',
  } as Record<string, string>,
  relayProblem: {
    unreachable: 'Nothing answers at that address',
    'not-a-relay': 'What answers there is not a relay',
    full: 'The relay is full',
    refused: 'The relay refused this computer',
    get replaced() {
      return `Another copy of ${APP.name} with this computer's key is using it`;
    },
    timeout: 'The relay did not answer in time',
    'no-ticket': "Can't reach the relay until one of your signed-in computers is on",
    'not-included': "Lumen's relay isn't on your account",
  } as Record<string, string>,
  relayWaiting: (problem: string, at: string) => `${problem}. Trying again at ${at}.`,
  relaySet: (a: string) => `Using the relay at ${a}. A phone paired before this needs pairing again to use it.`,
  relayCleared: 'The relay is no longer used.',
  pairedDevices: 'Paired devices',
  noDevices: ['No devices yet', 'Pair a phone to steer your agents from it.'],
  connectedNow: 'Connected',
  // CRYPTO.md "Links": how a device's or a linked computer's connection is protected.
  pqOn: 'Post-quantum protected',
  pqNotYet: 'Not post-quantum yet. Update it.',
  pqRefused: 'This device connected without post-quantum protection, so Lumen refused it. Update it.',
  pqRefusedComputer: 'This computer connected without post-quantum protection, so Lumen refused it. Update Lumen there.',
  lastSeen: (age: string) => `Last seen ${ago(age)}`,
  neverSeen: 'Not connected since it paired',
  pairedAgo: (age: string) => `paired ${ago(age)}`,
  renameDevice: 'Rename the device',
  removeDevice: 'Remove',
  removeDeviceAsk: (name: string) => `Remove ${name}?`,
  removeDeviceText: 'It stops reaching this computer at once. To use it again, pair it again.',
  deviceRemoved: (name: string) => (name ? `Removed ${name}.` : 'Removed the device.'),
  close: 'Close',
  devicesOff: "This engine can't pair devices.",
  osName: (o: string) => ({ android: 'Android', ios: 'iPhone', mac: 'Mac', windows: 'Windows', linux: 'Linux' })[o] ?? o,
};
