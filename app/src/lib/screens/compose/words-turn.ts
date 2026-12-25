// Round 9, lane turnui: the words of a working thread's head line, its message box, its queue, its fresh-start strip
// and its context gauge (docs/reports/R9-TURNUI.md).
import { WE } from '../../words-effects';

const cap = (s: string) => (s ? s[0].toUpperCase() + s.slice(1) : s);

export const WT9 = {
  // p1: the line under a working thread's title on a phone and the Fold: "Running a command · 42s". It follows the
  // pill's words (lane steps owns them) with the agent's name taken off, since the title row already names the thread.
  doing: (agent: string, kind?: Parameters<typeof WE.doing>[1]) => cap(WE.doing(agent, kind).slice(agent.length).trim().replace(/^is\s+/, '')),
  lineTip: (words: string) => `${words}. Tap for what it does now, with Stop.`,
  stop: 'Stop',
  send: 'Send',

  // p10: a queued message: what it waits for, one key, and the rest under "more".
  queued: 'Queued',
  waitsReply: 'Waits for this reply',
  waitsStep: 'Goes in after this step',
  waitsYou: 'Waits until you send it',
  waitsAgent: 'Waits for the agent',
  sendNow: 'Send now',
  more: 'More for this message',
  moreTitle: 'Queued message',
  edit: 'Edit',
  sendLater: 'Send later…',
  whenFree: 'Send when the agent is free',
  moveUp: 'Move up',
  moveDown: 'Move down',
  remove: 'Remove',
  place: (n: number, of: number) => `${n} of ${of} in the queue`,

  // p16: the agent menu says why the other agents are off while one works.
  lockedTail: 'Another agent can take over once it stops.',

  // THREAD-45: the send key's menu.
  inNewThread: 'Send in a new thread',
  inNewThreadTip: 'A new thread on the same project and agent, with these words as its first message.',

  // THREAD-40: a long paste becomes a file.
  pasteName: 'Pasted text.txt',
  pasteLog: 'Pasted text.log',
  pastedAsFile: (kb: number) => `The paste was ${kb} KB, so it is attached as a file.`,

  // THREAD-44: a long thread's strip above the box.
  longThread: 'Long thread',
  freshWhy: 'Agents do best with a fresh thread for each task.',
  withRecap: 'Start fresh with a recap',
  withRecapShort: 'With a recap',
  plainNew: 'New thread',
  projectChoice: 'For this project',
  askEach: 'Ask each time',
  alwaysRecap: 'Always recap in this project',
  neverAsk: "Don't suggest in this project",
  dismiss: 'Not now',
  freshQuestion: 'New thread?',
  longLine: 'This thread is getting long',
  freshLine: 'Start a new one with a recap you can edit.',
  startFresh: 'Start fresh',
  startFreshTip: 'Open a new thread with an editable recap',
  freshMore: 'More ways to start fresh',
  withRecapLine: 'Edit the recap before sending it.',
  withoutRecap: 'Without a recap',
  inProject: (name: string) => `In ${name}`,
  noProject: 'In threads without a project',
  alwaysRecapShort: 'Always recap',
  neverAskShort: "Don't suggest",
  recap: {
    head: (title: string) => `Picking up from the thread "${title}".`,
    for: 'What it was for:',
    since: 'What I asked since:',
    got: 'Where it got to:',
    next: 'What to do now: ',
    // build 16: a recap's draft row before she typed what to do
    draftTitle: (title: string) => `After “${title}”`,
  },

  // THREAD-23: the context gauge on the box.
  context: (pct: number) => `${pct}% context`,
  contextShort: (pct: number) => `${pct}%`,
  contextTip: (agent: string, pct: number, used: string, size: string) => `${pct}% of ${agent}'s context: ${used} of ${size} tokens`,
};

/** Tokens as people read them: 820, 82k, 1.2M. */
export function tokens(n: number): string {
  if (n < 1000) return String(n);
  if (n < 1e6) return `${Math.round(n / 1000)}k`;
  return `${(n / 1e6).toFixed(n < 1e7 ? 1 : 0).replace(/\.0$/, '')}M`;
}
