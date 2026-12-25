// Round 20 (lane readyview, Sam: "it should be open thread by default and users can choose whether its diffs or
// whatever"): what opens when a thread that is ready to review is opened from anywhere (a row of the Inbox, of the
// Review list or of the thread lists, a notification, J and K). This device's own, kept in the browser's storage as
// the text and Hide personal info are (prefs-r9.ts): a phone chooses apart from its computer.
//
//   lumen.readyOpens   'changes', 'commits' or 'checks'; absent is Thread, the default.
//
// Thread is the conversation, as for any other thread; its "Review the changes" key opens the review. Changes,
// Commits and Checks are the review on that tab. Commits and Checks exist only in a computer's review, and only for a
// thread on a branch of its own (Commits) or with a pull request (Checks); where a choice has no tab the thread opens.
// "Review the changes" always opens the changes, whatever is chosen.

export const READY_OPENS = ['thread', 'changes', 'commits', 'checks'] as const;
export type ReadyOpens = (typeof READY_OPENS)[number];
export const READY_KEY = 'lumen.readyOpens';

/** What the stored value means: anything this build does not know is the default. */
export function readyFrom(v: unknown): ReadyOpens {
  return typeof v === 'string' && (READY_OPENS as readonly string[]).includes(v) ? (v as ReadyOpens) : 'thread';
}

export function readyStored(): ReadyOpens {
  try {
    return readyFrom(localStorage.getItem(READY_KEY));
  } catch {
    return 'thread';
  }
}

export function readyStore(v: ReadyOpens) {
  try {
    if (v === 'thread') localStorage.removeItem(READY_KEY);
    else localStorage.setItem(READY_KEY, v);
  } catch {
    /* a page with no storage keeps it for this visit only */
  }
}

/** What a ready thread's review has here: its tabs at all (a computer's review; a phone's and a Fold's are its
 *  files only), Commits (a branch of its own, or a git project) and Checks (a pull request). */
export interface ReadyHas {
  tabs: boolean;
  commits: boolean;
  checks: boolean;
}

/** What opens. `asked`: the review was asked for by its key ("Review the changes"), so its changes, whatever is
 *  chosen. A choice with no tab here opens the thread. */
export function readyOpens(choice: ReadyOpens, has: ReadyHas, asked = false): ReadyOpens {
  if (asked) return 'changes';
  if (choice === 'commits') return has.tabs && has.commits ? 'commits' : 'thread';
  if (choice === 'checks') return has.tabs && has.checks ? 'checks' : 'thread';
  return choice;
}

/** The choices a device offers: all four on a computer, Thread and Changes where the review has no tabs (a phone, a
 *  Fold), unless one of the others is already chosen there, so what is chosen always shows as chosen. */
export function readyChoices(computer: boolean, chosen: ReadyOpens): ReadyOpens[] {
  if (computer || chosen === 'commits' || chosen === 'checks') return [...READY_OPENS];
  return ['thread', 'changes'];
}
