// Round 26, lane composer: the words of the thread while its computer is away (Sam's 33, drawing
// r26-notes/3-phone-offline.html), and of the message box beside a side chat or a helper (20).

const hm = (t: number) => new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }).format(t);
const dm = (t: number) => new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }).format(t);
const DAY = 24 * 60 * 60 * 1000;
/** "12:16" today, "23 Nov, 12:16" before. */
const at = (t: number, now: number) => (now - t < DAY && new Date(t).getDate() === new Date(now).getDate() ? hm(t) : dm(t));

export const WC26 = {
  // The head, in place of the thread's state.
  offline: 'Offline',
  // The one line under the head.
  showingAt: (t: number, now: number) => (t ? `Showing what you had at ${at(t, now)}` : 'Showing what you had'),
  reaching: (name: string) => `Reaching ${name}…`,
  retry: 'Retry',
  devices: 'Devices',
  // The one waiting line above the message box, and its sheet.
  waitFor: (n: number, name: string) => `${n} ${n === 1 ? 'waits' : 'wait'} for ${name}`,
  notSentN: (n: number) => (n === 1 ? '1 was not sent' : `${n} were not sent`),
  waitingFor: (name: string) => `Waiting for ${name}`,
  inOrder: 'They go in this order when it is back.',
  retryNow: 'Retry now',
  close: 'Close',
  message: 'Message',
  queueChange: 'Queue',
  openWaiting: (n: number, name: string) => `${n} ${n === 1 ? 'waits' : 'wait'} for ${name}. Show them`,
  // The send key while the computer is away: what is typed is queued.
  sendWhenBack: (name: string) => `Send when ${name} is back`,
  // A side chat's and a second opinion's level, which stays at Plan.
  staysPlan: 'This conversation has a fixed access level.',
};
