// Round 9, lane cards: the words of the cards that wait on the person (a plan to approve, an edit's change, a Deny
// with words, Full access, several questions, a secret) and of failures that name the fix. Plain sentences, as
// UI-RULES.md section 12 asks; the current Lumen's wording where it had one (Interaction.kt, Secret.kt,
// Messages.kt), in Lumen Next's own voice.
import { duration } from './time';
import { WKR } from './words-cards-req';

export const WK = {
  ...WKR,
  // A plan (THREAD-05)
  planTitle: 'Ready to build?',
  planSub: (agent: string) => `${agent} finished planning.`,
  planRead: 'Read it before any file changes.',
  planRow: (agent: string) => `${agent} has a plan`,
  approveAt: (level: string) => `Approved. It builds at ${level}.`,
  moreApprove: 'More ways to approve',
  approveFull: 'Approve with Full access',
  suggest: 'Suggest changes to the plan…',
  approved: (level?: string) => (level ? `Approved. It builds at ${level}.` : 'Approved.'),
  approvedBy: (agent: string, level?: string) => (level ? `Approved. ${agent} builds at ${level}.` : `Approved. ${agent} carries on.`),
  askedToBuild: 'Asked to build this plan',

  // A request (THREAD-07)
  change: 'The change',
  changeMore: (n: string) => `${n} more lines not shown. The whole change is in the review once it is made.`,
  newFile: 'A new file',

  // Questions (THREAD-06)
  anyThatApply: 'Choose any that apply',
  chooseOne: 'Choose one',
  orWords: 'Something else…',
  wordsOnly: 'Answer in words…',
  next: 'Next',
  back: 'Back',
  sendAnswers: 'Send answers',
  skipped: (agent: string) => `Skipped. ${agent} goes on with its own judgment.`,
  answeredAll: 'Answered.',
  unanswered: 'Not answered yet',
  answeredChip: 'Answered',
  question: (k: number, n: number) => `Question ${k} of ${n}`,
  pickEach: 'Answer each question first.',

  // A secret (THREAD-52)
  needs: (agent: string, name: string) => `${agent} needs ${name}`,
  secretPh: 'Paste or type it here',
  toPrism: 'Prism can pass this secret to commands during this task. The model receives a reference to it.',
  toAgent: (agent: string) => `Goes only to ${agent}, for this task. Lumen hides it from the conversation and from notifications.`,
  toFile: (file: string, agent: string) => `Saved to ${file}, which git ignores. ${agent} never sees the value.`,
  toFileAdded: (file: string, agent: string) => `Saved to ${file}, which goes into .gitignore. ${agent} never sees the value.`,
  dontShare: "Don't share",
  save: 'Save',
  saveWhy: 'Type or paste it first.',
  shared: (agent: string) => `Shared privately. ${agent} carries on.`,
  savedTo: (file: string) => `Saved to ${file}.`,
  secretRow: (agent: string, name: string) => `${agent} needs ${name}`,
  show: 'Show',
  hide: 'Hide',

  // Failures that name the fix (THREAD-08)
  failSub: {
    'not-installed': "Lumen runs the agent's own command-line tool. Install it once and every thread can use it.",
    'signed-out': 'Sign in again, then retry. Nothing in this thread is lost.',
    offline: 'Retry once the computer it runs on is back online.',
    limit: 'Wait for the limit to reset, or move this thread to another agent.',
  },
  resets: (ms: number, at?: string) => `It resets in ${duration(Math.max(ms, 60_000)).replace(/\s*\d+s$/, '')}${at ? `, at ${at}` : ''}.`,
  resume: 'Resume',
  resumeText: 'Continue where you left off.',
  resumeTip: 'The engine restarted while the agent worked. Resume asks it to go on.',

  // After an answer on a phone (p11)
} as const;
