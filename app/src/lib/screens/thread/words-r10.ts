// Round 10 (lane r10-thread): the words of the thread's column on a computer.
export const WT10 = {
  /** The message box's placeholder while a request waits in the thread on screen. */
  instead: (agent: string) => `Or tell ${agent} what to do instead…`,
  /** The line under the box, then. */
  answers: 'Sending it answers the request',
  /** The line under the box while an add-on's request waits (round 19): the box never answers that one. */
  addonAbove: 'Allow or Deny it above',
  allowMenu: 'How far to allow',
  /** A key's name with the key that presses it (round 14, pick E: no caps on the request's keys). */
  withKey: (label: string, key: string) => `${label} (${key})`,
  allowThread: 'Allow in this thread',
  allowProject: (p?: string) => (p ? `Always allow in ${p}` : 'Always allow in this project'),
  moreWays: 'More ways to allow…',
  in: 'in',
  showAll: 'Show all',
  showLess: 'Show less',
  /** The quiet record an answered request leaves. */
  chose: {
    once: 'You allowed it once.',
    thread: 'You allowed it in this thread.',
    project: (p?: string) => (p ? `You allowed it always in ${p}.` : 'You allowed it always in this project.'),
    all: 'You allowed everything, at Full access.',
    deny: 'You denied it.',
    note: 'You denied it and said:',
    waits: 'Your answer goes when the computer is back.',
  },
  shortcuts: 'Keys',
};
