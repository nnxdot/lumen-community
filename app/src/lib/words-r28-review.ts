// Round 28 (lane review, Sam's 111): the words of the Review page built on her repositories (screens/review/).

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export const WRV = {
  review: 'Review',
  lists: 'Review lists',
  repos: 'Repositories',
  allRepos: 'All repos',
  tabs: { needs: 'Needs you', prs: 'Pull requests', issues: 'Issues', security: 'Security' },
  health: {
    passing: (repo: string, branch?: string) => `${repo}: checks pass on ${branch ?? 'the default branch'}`,
    failing: (repo: string, branch?: string) => `${repo}: checks fail on ${branch ?? 'the default branch'}`,
    pending: (repo: string, branch?: string) => `${repo}: checks are running on ${branch ?? 'the default branch'}`,
    unknown: (repo: string) => `${repo}: no checks to show`,
  },
  // A row's one small line.
  failing: (n: number) => (n === 1 ? '1 check failing' : `${n} checks failing`),
  failingNone: 'Checks failing',
  wantsReview: 'Wants your review',
  changesAsked: 'Changes asked for',
  readyToMerge: 'Ready to merge',
  waitingChecks: 'Waiting on checks',
  waitingReview: 'Waiting on review',
  draft: 'Draft',
  open: 'Open',
  readyToLook: 'Ready to look at',
  assigned: 'Assigned to you',
  onIt: (agent: string) => `${agent} on it`,
  secretFound: 'Secret found',
  level: { critical: 'Critical', high: 'High', medium: 'Medium', low: 'Low', none: 'Alert' } as Record<string, string>,
  fixedIn: (v: string) => `fixed in ${v}`,
  noFix: 'no fix yet',
  codeScanning: 'code scanning',
  // Keys.
  fixWith: (agent: string) => `Fix with ${agent}`,
  fixWithAgent: 'Fix with an agent',
  seeChanges: 'See changes',
  reviewIt: 'Review',
  startThread: 'Start a thread',
  openPr: 'Open pull request',
  openAdvisory: 'Open advisory',
  openAlert: 'Open alert',
  openIssue: 'Open issue',
  openThread: 'Open thread',
  goesBack: (agent: string) => `Goes back to the ${agent} thread that made it`,
  more: (n: number) => `${n} more`,
  moreWhy: 'waiting on others or ready to merge',
  // The start box.
  message: 'Message',
  project: 'Project',
  agent: 'Agent',
  noProject: 'No project',
  started: (agent: string) => `${agent} is on it.`,
  sent: (agent: string) => `Sent to ${agent}.`,
  // States.
  nothing: 'Nothing needs you.',
  nothingHere: { prs: 'No open pull requests.', issues: 'No open issues given to you.', security: 'No open security alerts.' },
  reading: 'Reading GitHub…',
  noRepos: 'None of your projects is on GitHub yet. Add one, or set its repository in Project Settings.',
  connect: 'Connect GitHub to see your pull requests, issues and alerts here.',
  connectKey: 'Connect GitHub',
  missing: 'GitHub’s command line program is not on this computer.',
  failed: 'GitHub could not be read just now.',
  tryAgain: 'Try again',
  refresh: 'Read again',
  read: (age: string) => `Read ${age}`,
  repoFailed: (repo: string) => `${repo} could not be read.`,
  // Security lists the sign-in may not read.
  gapScope: (kinds: string, repos: string) => `${kinds} need more permission for ${repos}. Sign in to GitHub again to allow security alerts.`,
  gapKind: { dependabot: 'Dependabot alerts', code: 'Code scanning alerts', secret: 'Secret scanning alerts' } as Record<string, string>,
  // Messages written for an agent.
  fixChecks: (n: number, repo: string, names: string[]) =>
    `The checks on pull request #${n} in ${repo} are failing${names.length ? `: ${names.join(', ')}` : ''}. Find out why, fix it and push the fix to the pull request.`,
  fixAdvisory: (pkg: string, to: string | undefined, file: string | undefined, title: string, url: string) =>
    `Move ${pkg} to ${to ?? 'a version without the fault'}${file ? ` in ${file}` : ''}. GitHub says: ${title} (${url}). Run the tests after.`,
  fixSecret: (what: string, repo: string, url: string) =>
    `GitHub found a ${what} in ${repo} (${url}). Take it out of the code, read it from the environment instead, and tell me which key to revoke.`,
  fixCode: (title: string, path: string | undefined, url: string) => `Fix the code scanning alert "${title}"${path ? ` in ${path}` : ''} (${url}).`,
  fixIssue: (n: number, title: string, url: string) => `Fix #${n}: ${title}\n${url}`,
  count: (n: number) => plural(n, 'thing needs you', 'things need you'),
};
