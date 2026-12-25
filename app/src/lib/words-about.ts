// Round 15 (lane about, docs/reports/R15-ABOUT.md): the words a phone, a tablet or a Fold uses for itself and for the
// computer it steers, where a computer's app says "This computer". A module of its own, small; the same rules as
// words.ts.
import { APP } from './app-name.svelte';

export const WAB = {
  /** The head of the card for the device in the hand. */
  thisPhone: 'This phone',
  /** The head of the card for the computer the device steers. */
  connectedTo: 'Connected to',
  engine: 'Engine',
  /** The app's line in the phone's card. */
  appLine: (v: string) => `${APP.name} ${v}`,
  /** A phone's system as a person reads it: "Android 15", "iOS 18.1", or the system alone when its version is not known. */
  systemLine: (os: string, version: string | null) => (version ? `${os} ${version}` : os),
  /** Under Copy details on a phone. */
  copyText: 'Versions of this phone and its computer, ready to paste. No paths or names.',
  /** The computer's tag in a list of machines seen from a phone. */
  pairedTag: 'paired here',
  /** The paired computer before its name is known. */
  yourComputer: 'your computer',
  // Copy details on a phone: each part says whose it is.
  phoneDetails: 'This phone',
  computerDetails: 'Connected to',
};
