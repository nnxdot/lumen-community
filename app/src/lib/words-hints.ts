// r12-activity (concept 6): the words of a thread's centred hints, "from → to" with each side's mark or icon
// (screens/thread/NoticeLine.svelte). A notice written before the engine carried what a change came from keeps its
// sentence (W.notice), which names only the new.
import type { AccessApplies, NoticeKind } from './protocol/types';

export const WH = {
  /** Between from and to, for a screen reader (the arrow is a picture). */
  to: 'to',
  switchedTo: 'Switched to',
  effort: (e: string) => `Effort ${e.toLowerCase()}`,
  /** What follows an access change while a reply works (PROTOCOL.md "Access while a reply works"). */
  applies: (a: AccessApplies | undefined, agent: string) =>
    a === 'now' ? `${agent} works at it from now.` : a === 'held' ? `${agent} can't switch while it works, so Lumen stops this reply at the first step the new level doesn't allow.` : a === 'next' ? 'From your next message; this reply goes on as it began.' : '',
};

/** Each kind's icon (drawn as in concept 6); the access and agent changes draw their own marks. */
export const NOTICE_ICON: Partial<Record<NoticeKind, string>> = {
  // Round 13: a stop sign (a filled square in a circle, as the box's Stop key), not an empty box that reads as a checkbox.
  stopped: 'circle-stop',
  'access-held': 'shield-alert',
  retried: 'rotate-ccw',
  'engine-restarted': 'refresh-cw',
  restored: 'archive-restore',
  'restore-undone': 'undo-2',
  'worktree-made': 'git-branch',
  merged: 'git-merge',
  discarded: 'x',
  committed: 'git-commit-horizontal',
  pushed: 'arrow-up',
  'pr-opened': 'git-pull-request',
  reverted: 'undo-2',
  'budget-stopped': 'circle-pause',
  'pr-watch': 'git-pull-request',
  'pr-merged': 'git-merge',
  switched: 'git-branch',
  'setup-ran': 'terminal',
  'setup-failed': 'circle-x',
  'setup-held': 'circle-pause',
  'effort-changed': 'sliders-horizontal',
  'model-changed': 'bot',
  imported: 'download',
};
/** The kinds whose detail is a branch or a commit: it is shown in the code face. */
export const NOTICE_MONO: NoticeKind[] = ['worktree-made', 'committed', 'pushed', 'switched'];
