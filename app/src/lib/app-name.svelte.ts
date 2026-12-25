// Round 26 (C8): the app's own name on the device it runs on, from one place. The app replaced the old Lumen by name
// on a Mac and on Android (and iOS) as "Lumen"; the Windows and Linux builds are still "Lumen Next". The shell says
// which system it is (Shell.info().os, read once in Host.svelte); until it has, the web view's own user agent says the
// same. Words read `APP.name` when they are shown, so a sentence never holds a fixed name. A sentence about the app on
// another device (the computer a phone steers, the phone a computer pairs) says "Lumen", the name of the family.
import { iPadWebView } from './platform';

export type ShellOs = 'mac' | 'windows' | 'linux' | 'android' | 'ios';

/** The app's name on a system. */
export const nameOn = (os: ShellOs): string => (os === 'windows' || os === 'linux' ? 'Lumen Next' : 'Lumen');

/** The system by the web view's user agent (Android before Linux: its user agent says both). */
export function osOf(ua: string): ShellOs {
  if (/android/i.test(ua)) return 'android';
  if (/iphone|ipad|ipod/i.test(ua)) return 'ios';
  if (/macintosh|mac os x/i.test(ua)) return 'mac';
  if (/windows/i.test(ua)) return 'windows';
  if (/linux|x11|cros/i.test(ua)) return 'linux';
  return 'mac';
}

function guess(): ShellOs {
  if (typeof navigator === 'undefined') return 'mac';
  return iPadWebView() ? 'ios' : osOf(navigator.userAgent);
}

const s = $state({ name: nameOn(guess()) });

export const APP = {
  /** "Lumen" or "Lumen Next", by the device it runs on. */
  get name(): string {
    return s.name;
  },
};

/** The shell's own word on what system it is (Host.svelte). */
export function appNameFrom(os: ShellOs): void {
  s.name = nameOn(os);
}

/** The name of the app on another device. */
export const OTHER = 'Lumen';
