// The words of a computer that is away (REMOTE.md, round 9): the offline copy's line, the outbox's line under each
// waiting message, and the Allow rule. Plain words; a computer's name where it is known.

const DAY = 24 * 60 * 60 * 1000;
const hm = (t: number) => new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }).format(t);
const dm = (t: number) => new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short' }).format(t);

export const WO = {
  // The copy's line, at the top of the list and of a thread.
  offline: 'Offline, showing what you had',
  /** "since 10:31" today, "since 23 Nov" before (as words-reach.ts says it). */
  since: (at: number, now: number) => `since ${now - at < DAY && new Date(at).getDate() === new Date(now).getDate() ? hm(at) : dm(at)}`,
  reaching: (name: string) => `Reaching ${name}…`,
  reachingRest: 'showing what you had',
  offlineThread: 'It shows as it was. What you send waits and goes when it is back.',
  offlineAsk: (name: string) => `Deny waits for ${name}. Allow waits only with all of the request on screen.`,
  tryAgain: 'Try again',
  toGo: (n: number) => (n === 1 ? '1 waits to go' : `${n} wait to go`),
  notKept: (name: string) => `Not kept on this phone. It opens when ${name} is back.`,
  // Toasts.
  waits: (name: string) => `Waits for ${name}. It goes when it's back.`,
  cantNow: (name: string) => `${name} can't be reached. This can't wait for it. Try again when it's back.`,
  filesNeed: (name: string) => `Files need ${name} there. Send them when it's back.`,
  allowNeeds: (_name: string) => 'Show all of the request to allow it.',
  allowWaits: (name: string) => `Allowed here. It reaches ${name} when it's back, if the request is still the same.`,
  answerWaits: (name: string) => `Your answer waits for ${name}.`,
  // When one that waited is settled.
  went: (name: string) => `What waited went to ${name}.`,
  changed: (name: string) => `The request changed before your Allow reached ${name}. Nothing was allowed.`,
  gone: 'It had already gone to the agent.',
  refusedNote: (name: string) => `${name} didn't take what waited. It says why under it.`,
  // The line under a waiting one.
  waitsFor: (name: string) => `Waits for ${name}`,
  sending: 'Sending…',
  maybe: (name: string) => `May have reached ${name} · goes once`,
  maybeTip: (name: string) => `It may be on ${name} already. When ${name} answers, Lumen sends it again with the same id, and ${name} does it only once.`,
  notSent: 'Not sent',
  tooOld: 'Too old to send',
  cancel: 'Cancel',
  copy: 'Copy',
  remove: 'Remove',
  copied: 'Copied',
  // What a queue change or an answer is, shown in its line.
  allowOnce: 'Allow once',
  allowThread: 'Allow in this thread',
  allowProject: 'Allow in this project',
  deny: 'Deny',
  answer: (t: string) => `Answer: ${t}`,
  unqueue: (t: string) => `Remove from the queue: ${t}`,
  requeue: (t: string) => `Change in the queue: ${t}`,
  sendNow: (t: string) => `Send now: ${t}`,
  queueChange: 'A change to the queue',
  // Search.
  searchedCopy: (names: string[]) => `${names.join(', ')} can't be reached, so Lumen searched the titles of what you had.`,
};
