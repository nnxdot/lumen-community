// Lane join (round 16): what a GitHub link names, read from its address alone: the part of gh-ref.ts a computer's
// first script needs (the click reads its link with it). The short forms in text, a remote's repository and a page's
// label stay in gh-ref.ts, which loads with what draws them (the reply reader, a GitHub page).

/** What a GitHub link names. `issue` may turn out to be a pull request (GitHub's own /issues/N goes to one, and a
 *  short `owner/repo#N` names either): the page asks for the issue and goes to the pull request when it is one. */
export type GhAt = {
  repo: string;
  /** Round 17: `prs` and `issues`, the repository's lists in the GitHub pane (never read from an address). */
  k: 'pr' | 'issue' | 'commit' | 'tree' | 'blob' | 'repo' | 'prs' | 'issues';
  n?: number;
  sha?: string;
  ref?: string;
  path?: string;
  /** A pull request's tab the link names: /files (or /changes), /commits, /checks. */
  tab?: 'files' | 'commits' | 'checks';
  href: string;
};

export const OWNER = '[A-Za-z0-9](?:[A-Za-z0-9]|-(?=[A-Za-z0-9])){0,38}';
export const NAME = '[A-Za-z0-9._][A-Za-z0-9._-]{0,99}';
/** github.com's own pages, never an owner. */
export const NOT_OWNERS = new Set(
  'about account apps blog codespaces collections contact customer-stories dashboard enterprise enterprises events explore features github-copilot issues join login logout marketplace new notifications organizations orgs pricing pulls readme search security settings site sitemap sponsors stars team topics trending users'.split(' '),
);
const URL_RE = new RegExp(`^https?://(?:www\\.)?github\\.com/(${OWNER})/(${NAME})(/[^?#]*)?(?:[?#].*)?$`, 'i');

export function okName(name: string) {
  return name !== '.' && name !== '..' && !name.toLowerCase().endsWith('.git');
}

/** A GitHub address read: a repository, an issue, a pull request (and its files, commits or checks, a comment on it),
 *  a commit, a tree or a file. Any other page on GitHub (Actions, releases, a user, the site's own) is not one. */
export function readGh(href: string): GhAt | null {
  const m = URL_RE.exec(href.trim());
  if (!m || NOT_OWNERS.has(m[1].toLowerCase())) return null;
  let name = m[2];
  if (name.toLowerCase().endsWith('.git') && !m[3]) name = name.slice(0, -4);
  if (!okName(name)) return null;
  const repo = `${m[1]}/${name}`;
  const rest = (m[3] ?? '').replace(/\/+$/, '');
  if (!rest) return { repo, k: 'repo', href };
  let x: RegExpExecArray | null;
  if ((x = /^\/pull\/(\d{1,9})(?:\/(files|changes|commits|checks)(?:\/.*)?)?$/.exec(rest)) && Number(x[1]) > 0) {
    const tab = x[2] === 'changes' ? 'files' : (x[2] as GhAt['tab']);
    return { repo, k: 'pr', n: Number(x[1]), ...(tab ? { tab } : {}), href };
  }
  if ((x = /^\/issues\/(\d{1,9})$/.exec(rest)) && Number(x[1]) > 0) return { repo, k: 'issue', n: Number(x[1]), href };
  if ((x = /^\/commit\/([0-9a-f]{7,40})$/i.exec(rest))) return { repo, k: 'commit', sha: x[1].toLowerCase(), href };
  if ((x = /^\/tree\/([^/]+)(?:\/(.+))?$/.exec(rest))) return { repo, k: 'tree', ref: dec(x[1]), ...(x[2] ? { path: dec(x[2]) } : {}), href };
  if ((x = /^\/blob\/([^/]+)\/(.+)$/.exec(rest))) return { repo, k: 'blob', ref: dec(x[1]), path: dec(x[2]), href };
  return null;
}
function dec(s: string) {
  try {
    return decodeURIComponent(s);
  } catch {
    return s;
  }
}

