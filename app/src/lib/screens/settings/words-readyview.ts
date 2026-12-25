// Round 20 (readyview): the words of Settings → General → Ready for review.
import type { ReadyOpens } from '../../state/ready-opens';

export const WRV = {
  head: 'Ready for review',
  label: 'When a thread is ready for review, open',
  /** A phone's and a Fold's row, under the heading Ready for review: room for the choice beside it. */
  labelShort: 'Opens to',
  choice: { thread: 'Thread', changes: 'Changes', commits: 'Commits', checks: 'Checks' } satisfies Record<ReadyOpens, string>,
  what: {
    thread: 'The conversation, as any other thread',
    changes: 'The files it changed, with their diffs',
    commits: 'What its branch has that its base lacks',
    checks: 'Its pull request and its checks',
  } satisfies Record<ReadyOpens, string>,
  help: {
    thread: 'Its conversation opens, as any other thread. Review the changes opens its diffs.',
    changes: 'Its review opens on the files it changed. Its Thread tab has the conversation.',
    commits: 'Its review opens on Commits. A thread with no branch of its own opens to its conversation.',
    checks: 'Its review opens on Checks. A thread with no pull request opens to its conversation.',
  } satisfies Record<ReadyOpens, string>,
  onlyComputer: 'Commits and Checks are in a computer\'s review. Here the thread opens to its conversation.',
};
