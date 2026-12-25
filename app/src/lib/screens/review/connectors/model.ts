export const providers = {
  gitlab: { name: 'GitLab', host: 'gitlab.com', scope: 'Personal access token with read_api', field: 'Project path', hint: 'group/subgroup/project', pulls: 'Merge requests' },
  gitea: { name: 'Gitea', host: 'gitea.com', scope: 'Access token with read:issue and read:repository', field: 'Repository', hint: 'owner/repo', pulls: 'Pull requests' },
  bitbucket: { name: 'Bitbucket', host: 'api.bitbucket.org', scope: 'Atlassian API token with read:pullrequest:bitbucket', field: 'Repository', hint: 'workspace/repo', pulls: 'Open pull requests' },
  linear: { name: 'Linear', host: 'api.linear.app', scope: 'Personal API key with read access to the team', field: 'Team key', hint: 'ENG', pulls: '' },
  jira: { name: 'Jira', host: 'api.atlassian.com', scope: 'Scoped Atlassian API token with read:jira-work', field: 'Project key', hint: 'PROJ', pulls: '' },
} as const;

export type Provider = keyof typeof providers;
export const choices = Object.keys(providers) as Provider[];
export type Scope = { provider: Provider; cloud: string };
export type Filters = Scope & { project: string; pulls: boolean; search: string };
export type Item = {
  key: string; number: number; title: string; state: string; person: string;
  updated: string; description: string; source: string; target: string;
};
export type Page = { rows: Item[]; next: string | null };

export function allowed(native: boolean, touch: boolean, app: { client: boolean; guest: unknown; status: string }) {
  return native && !touch && !app.client && !app.guest && app.status === 'open';
}

export function scope(provider: Provider, cloud: string): Scope {
  return { provider, cloud: provider === 'jira' ? cloud.trim().toLowerCase() : '' };
}

export function readRequest(filters: Filters, cursor: string | null = null, number?: number) {
  const { provider, project, pulls, search, cloud } = filters;
  const tracker = !providers[provider].pulls;
  const normalized = tracker ? project.trim().toUpperCase() : project.trim();
  const query = search.trim();
  // Open an exact key in the selected project. A different team's key stays a title search.
  const suffix = tracker && query.toUpperCase().startsWith(normalized + '-')
    ? query.slice(normalized.length + 1)
    : query.startsWith('#') ? query.slice(1) : '';
  if (!number && /^[1-9][0-9]{0,9}$/.test(suffix) && Number(suffix) <= 0xffffffff) number = Number(suffix);
  return {
    action: 'read',
    ...scope(provider, cloud),
    read: {
      project: normalized,
      pulls: provider === 'bitbucket' || (!tracker && pulls),
      search: number ? '' : query,
      cursor: number ? null : cursor,
      number: number ?? null,
    },
  };
}

// Only known, static wording reaches the UI. Never surface an IPC exception or HTTP response.
const errors = {
  invalid: 'Check the project and search fields.',
  cloud: 'Enter the Jira Cloud ID for this site, including the hyphens.',
  project: 'Check the path or key against the example above.',
  credential: 'Check the token and any required email address.',
  missing: 'No readable credential. Unlock the system key store or add a token.',
  store: 'Could not confirm the change. Check your system key store.',
  access: 'Access denied. Check token expiry, scopes and project permissions.',
  unavailable: 'Item or project unavailable. Check the name and your access.',
  limited: 'Rate limit reached. Try again later.',
  query: 'Check your search terms. Try simpler words without quotes or backslashes.',
  large: 'This response is too large to display. Narrow your search.',
  graphql: 'Linear could not complete this query. Check team access and try again.',
  response: 'The service returned an unexpected result.',
};
export function message(error: unknown) {
  return typeof error === 'string' && Object.prototype.hasOwnProperty.call(errors, error)
    ? errors[error as keyof typeof errors]
    : 'Could not reach this service. Check your connection and try again.';
}

export function updated(date: string) {
  const time = Date.parse(date);
  return Number.isFinite(time) ? new Date(time).toLocaleDateString() : '';
}

export type Section = 'comments' | 'files';
export function sections(provider: Provider, pulls: boolean): Section[] {
  return pulls && (provider === 'gitlab' || provider === 'gitea') ? ['comments', 'files'] : ['comments'];
}
export function activityRequest(filters: Filters, number: number, section: Section) {
  if (!Number.isInteger(number) || number <= 0 || number > 0xffffffff || !sections(filters.provider, filters.pulls).includes(section)) {
    throw 'invalid';
  }
  const request = readRequest(filters, null, number);
  return { ...request, read: { ...request.read, section } };
}
