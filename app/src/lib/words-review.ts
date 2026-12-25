// The words a review's polish adds (polish lane D, R4-REQUESTS.md): loaded with the review, never in the first script.
import type { FileStatus } from './protocol/types';

/** A file's letter badge and its name for a screen reader (polish 14). */
export const FILE_STATUS: Record<FileStatus, [letter: string, name: string]> = {
  added: ['A', 'Added'],
  modified: ['M', 'Modified'],
  deleted: ['D', 'Deleted'],
  renamed: ['R', 'Renamed'],
};

export const WRV = {
  /** The five figures over a review's summary (polish 27). */
  filesChanged: (n: number) => (n === 1 ? 'file changed' : 'files changed'),
  linesAdded: (n: number) => (n === 1 ? 'line added' : 'lines added'),
  linesRemoved: (n: number) => (n === 1 ? 'line removed' : 'lines removed'),
  commits: (n: number) => (n === 1 ? 'commit' : 'commits'),
  worked: 'worked',
  figures: 'The review in numbers',
  /** A changed line's changed words, for a screen reader (31). */
  removedWords: 'removed',
  addedWords: 'added',
};

const pl = (n: number, one: string, many: string) => `${NF.format(n)} ${n === 1 ? one : many}`;
const NF = new Intl.NumberFormat();

/** Round 9 (lane review): the files column, Unified and Split, revert and stage, Commit Staged. */
export const WRG = {
  changes: 'Changes',
  files: (n: number) => pl(n, 'file', 'files'),
  backToList: 'Back to the list',
  showFiles: 'Show the files',
  filesOf: 'The changed files',
  topFolder: 'Top of the project',
  comments: (n: number) => pl(n, 'comment', 'comments'),
  viewedTick: 'Viewed',
  notViewedTick: 'Not viewed yet',
  fileOf: (i: number, n: number) => `File ${NF.format(i)} of ${NF.format(n)}`,
  sendComments: (n: number, agent: string) => `Send ${pl(n, 'comment', 'comments')} to ${agent}`,
  viewedNext: 'Mark viewed and next',
  allViewed: 'Every file is viewed.',
  kFile: 'file',
  kViewed: 'viewed',
  kComment: 'comment',
  kList: 'list',
  // Unified and Split (SHELL-30)
  unified: 'Unified',
  split: 'Split',
  diffAs: 'Show diffs',
  splitNarrow: 'Side by side needs a wider pane',
  // a comment under its line
  you: 'You',
  commentOn: (line: number, agent: string) => `Line ${NF.format(line)} · goes to ${agent} when you send`,
  remove: 'Remove',
  // staging (PANELS-02)
  stage: 'Stage',
  unstage: 'Unstage',
  stageFile: 'Stage file',
  unstageFile: 'Unstage file',
  staged: 'Staged',
  partStaged: 'Part staged',
  stagedTip: 'In the index, ready for Commit staged',
  partTip: 'Some of this change is in the index',
  stageHunk: 'Stage this change',
  unstageHunk: 'Unstage this change',
  stagedFile: 'File staged',
  unstagedFile: 'File unstaged',
  stagedHunk: 'Change staged',
  unstagedHunk: 'Change unstaged',
  commitStaged: 'Commit staged',
  committed: (short: string) => `Committed ${short}.`,
  commitStagedText: (n: number, branch: string) => `${n === 1 ? 'The one staged file goes' : `The ${NF.format(n)} staged files go`} into one commit${branch ? ` on ${branch}` : ''}. What is not staged stays as it is.`,
  stagedFiles: 'Staged',
  partOf: 'part of its change',
  // reverting (PANELS-01)
  revert: 'Revert',
  revertFile: 'Revert file',
  revertHunk: 'Revert this change',
  revertAskFile: (name: string) => `Revert ${name}?`,
  revertAskHunk: 'Revert this change?',
  revertTextFile: (status: string) =>
    (status === 'added' ? 'The new file is deleted.' : status === 'deleted' ? 'The file comes back as the last commit has it.' : status === 'renamed' ? 'The file goes back to its old name and its last commit.' : 'The file goes back to how the last commit has it.') +
    ' Lumen keeps a copy of the files first, so Undo in the thread brings this back.',
  revertTextHunk: 'These lines go back to how the last commit has them. The rest of the file stays. Lumen keeps a copy of the files first, so Undo in the thread brings this back.',
  revertFailed: 'The change was not reverted.',
  reverted: 'Reverted. A copy was kept.',
  revertWorking: 'Not while the agent works.',
  more: (name: string) => `More for ${name}`,
  hunkMore: 'More for this change',
};
