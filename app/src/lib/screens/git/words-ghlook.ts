// Round 17 (github): the words of the GitHub pane's tabs and lists, and a link's chip in a message.
export const WGK = {
  tabs: 'In the repository',
  code: 'Code',
  prs: 'Pull requests',
  issues: 'Issues',
  open: 'Open',
  closed: 'Closed',
  none: (open: boolean, prs: boolean) => `No ${open ? 'open' : 'closed'} ${prs ? 'pull requests' : 'issues'}.`,
  state: { open: 'Open', draft: 'Draft', merged: 'Merged', closed: 'Closed' } as Record<string, string>,
  kind: { pr: 'Pull request', issue: 'Issue', repo: 'Repository' } as Record<string, string>,
};
