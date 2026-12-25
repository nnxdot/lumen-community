// Round 10 (lane r10-thread): how a key is named on its cap, by the app's platform rule. On a Mac Return and Shift are
// their symbols (↵, ⇧) and the modifier is ⌘; on Windows and Linux they are the words Enter and Shift, and ⌘ is Ctrl.
// A cap is written once in either form and shown in the form of the computer it is on.
import { detectOs, type Os } from '../platform';

let pageOs: Os | undefined;
/** The page's own computer, for a cap drawn where the app's context is not (a tooltip). */
export const osOfPage = (): Os => (pageOs ??= detectOs(typeof location === 'undefined' ? undefined : new URLSearchParams(location.search)));

export function capWord(os: Os, k: string): string {
  // A Mac: Return and Shift as their symbols. Its modifier is already ⌘ where the app wrote one (withMod); a cap that
  // says Ctrl on a Mac means Control (the terminal's Ctrl `), and stays.
  if (os === 'mac') return k.replace(/\bShift\b\s*/g, '⇧').replace(/\b(Enter|Return)\b/g, '↵');
  return k.replace(/⌘/g, 'Ctrl ').replace(/⇧\s*/g, 'Shift ').replace(/↵/g, 'Enter').replace(/\s+/g, ' ').trim();
}
