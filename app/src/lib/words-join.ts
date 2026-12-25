// Joining by one approval and Lumen's relay through the account (docs/JOIN.md): the words of the request card on
// her devices, the new phone's pages, the Lumen Relay row, New Relay Address and the set's history. Loaded with them.
import type { AccountJoin, DeviceOs, HistoryEntry } from './protocol/types';

const os = (o?: DeviceOs) => (o === 'ios' ? 'an iPhone' : o === 'android' ? 'an Android phone' : 'a phone');

export const WJ = {
  // The request card on a device already in the set (Account, and Devices on a computer).
  head: 'New phones asking to join',
  asks: 'A phone signed in to your account asks to join your devices',
  asksNote: (mins: number) => `Approve it only if you have it with you. ${mins < 1 ? 'Less than a minute' : mins === 1 ? '1 minute' : `${mins} minutes`} left.`,
  approve: 'Approve…',
  // r17-terms: where a device of hers is approved or paired (her set has her own devices only).
  ownDevices: 'Only your own devices. Anyone using it can use your agents and their plans.',
  notMine: 'Not mine',
  elsewhere: 'Another device of yours is answering this request.',
  waiting: 'Waiting for the phone to show its digits…',
  claims: (name: string, o?: DeviceOs) => `"${name}", ${os(o)}, asks to join`,
  claimsNote: 'That name is what it says about itself. The six digits on its screen are the check.',
  typeSix: 'Type the six digits it shows',
  sixLabel: 'The six digits on the new phone',
  oneTry: 'You get one try. Wrong digits end this request.',
  approveIt: 'Approve',
  signing: 'Approving on this phone…',
  signFailed: 'This phone could not sign its approval. Approve it on a computer instead.',
  confirmHead: (name: string) => `Type these four digits on "${name}"`,
  confirmNote: 'Only on that phone, and never anywhere else. It joins once they match.',
  done: 'Done',
  ended: {
    digits: "Those weren't the digits it showed, so nothing was added. Ask again on the phone.",
    expired: 'The request ran out of time. Nothing was added.',
    refused: 'Refused. Nothing was added.',
    ended: 'The phone stopped asking. Nothing was added.',
    mismatch: "What came back didn't check out, so nothing was added. Ask again on the phone.",
  } as Record<NonNullable<AccountJoin['why']>, string>,
  dismiss: 'OK',
  tile: (n: number) => (n === 1 ? '1 phone asks to join' : `${n} phones ask to join`),

  // The new phone (Connect, before it has a computer).
  withAccount: 'Join with your account',
  steps: ['Sign in with GitHub, here.', 'Ask to join, and type the six digits it shows on a phone or computer you already use.', 'Type the four digits that device then shows, here.'],
  picTitle: 'A phone asks to join',
  picText: 'Type the six digits it shows',
  picCaption: 'What your other device shows',
  joinTitle: 'Join your devices',
  joinLead: 'Nothing is joined until you approve this phone on a device you already use.',
  signIn: 'Sign in with GitHub',
  codeHead: 'Type this code at GitHub',
  codeHelp: 'GitHub asks who you are. Lumen never sees your password. This page moves on by itself.',
  openGitHub: 'Open GitHub',
  copy: 'Copy',
  waitingGitHub: 'Waiting for GitHub…',
  signedIn: (login: string) => `Signed in as ${login}`,
  computers: (n: number) =>
    n === 0
      ? 'Your account lists no computer yet. You can still ask, because a phone of yours that has joined can approve this one.'
      : `Your account lists ${n === 1 ? '1 computer' : `${n} computers`}. This phone sees their names once it has joined.`,
  ask: 'Ask to join',
  asking: 'Open Lumen on a phone or computer you already use. Its Account page shows the request. Choose Approve… there.',
  showSix: 'Type these six digits on your other device',
  waitingApprove: 'Waiting for your other device…',
  approvedBy: (name: string) => `"${name}" approved this phone`,
  typeFour: 'Type the four digits it shows',
  fourLabel: 'The four digits on your other device',
  join: 'Join',
  joining: 'Joining…',
  oneTryFour: 'You get one try. Wrong digits end this request.',
  failed: {
    digits: "Those weren't the digits your other device shows, so this phone didn't join. Start again.",
    refused: "Your other device said this phone isn't yours. Nothing was joined.",
    ended: 'The request ended. Nothing was joined.',
    expired: 'The request ran out of time. Start again.',
    mismatch: "What came back didn't check out, so nothing was joined. Start again.",
    unreachable: "Lumen's relay can't be reached right now. Check this phone's connection and start again.",
  } as Record<string, string>,
  again: 'Start again',
  cancel: 'Cancel',
  signOut: 'Sign out',
  back: 'Back',
  notBuilt: "Lumen's relay isn't set up in this build, so a phone joins with a code shown on your computer.",
  problems: {
    unreachable: "Lumen's relay can't be reached right now.",
    'not-a-service': "That address isn't Lumen's relay.",
    refused: 'The account service said no.',
    'too-many': 'Too many tries. Wait a minute and start again.',
    ended: 'You were signed out. Sign in again.',
    denied: 'You said no at GitHub. Nothing was signed in.',
    expired: 'The code ran out of time. Start again.',
    provider: "GitHub didn't answer. Try again in a moment.",
  } as Record<string, string>,

  // The Lumen Relay row and New Relay Address (Settings → Devices).
  lumen: 'Lumen Relay',
  lumenOn: "Your phones reach this computer away from home through Lumen's relay.",
  lumenOff: 'Off. Phones reach this computer on the same network only, or through a relay of your own.',
  lumenSignedOut: 'Comes on when you sign in to your account. Nothing to type.',
  lumenNotBuilt: "Lumen's relay isn't set up in this build. You can use a relay of your own.",
  lumenNotIncluded: "The relay comes with Lumen Pro, which isn't out yet. The same network and your own relay work as before.",
  lumenOwnFirst: 'On, and waiting. Lumen uses your own relay while one is set.',
  /** How the connection to Lumen's relay stands, in its own words (a phone paired before learns it too). */
  reach: { off: 'Waits for "On this network" to be on.', connecting: 'Connecting…', online: 'Connected.', waiting: "Can't reach it now; trying again." } as Record<string, string>,
  signInKey: 'Sign in',
  own: 'Your own relay',
  ownNone: "Your own relay: none, so Lumen uses its own.",
  ownNoneAtAll: 'Your own relay: none set.',
  newAddress: 'New relay address',
  newWhy: "If another computer answers at this one's relay address, such as a copy of its data folder, give this one its own.",
  newAsk: 'Give this computer a new relay address?',
  newText:
    "Its address at the relay changes. Phones connected now follow at once; a phone that isn't connected follows the next time it reaches this computer on its network. Nothing else changes.",
  newYes: 'New address',
  newDone: 'This computer has a new relay address',

  // History (CONNECT-29) and who has heard a removal (CONNECT-62).
  history: 'History',
  historyNote: 'Who added, removed and renamed what, as the list itself says it. Times are by the device that made each change.',
  more: (n: number) => `Show ${n} more`,
  none: 'Nothing has changed in your set yet.',
  line(e: HistoryEntry): string {
    const m = e.member.name || 'A device';
    const by = e.by.name || 'a device';
    switch (e.kind) {
      case 'add':
        return e.by.id === e.member.id ? `${m} started this set` : `${m} added by ${by}`;
      case 'remove':
        return e.by.id === e.member.id ? `${m} left` : `${m} removed by ${by}`;
      case 'name':
        return `Renamed "${m}" by ${by}`;
      default:
        return `${m} gave its key`;
    }
  },
  heardAll: (n: number) => (n === 1 ? 'This computer has it' : `All ${n} computers have heard`),
  heardSome: (yes: number, all: number) => `${yes} of ${all} computers have heard`,
  notYet: (names: string[]) => (names.length === 1 ? `${names[0]} hasn't yet` : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]} haven't yet`),
};
