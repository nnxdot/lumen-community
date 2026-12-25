// Round 16, lane ghlinks: what a GitHub link names, read from its address alone (never fetched), and the short forms
// drawn as links in text (`owner/repo#123`, `owner/repo@sha`, `#123` in a thread whose project is on GitHub). In the
// first script, small: the markdown reader splits its text with it, and the click reads its link with it. Lane join:
// the link's reader is gh-url.ts (first script); this module loads with the reply reader and a GitHub page.

import { NAME, NOT_OWNERS, OWNER, okName, type GhAt } from './gh-url';
export { readGh, type GhAt } from './gh-url';

/** The address of `owner/repo#n` (GitHub sends /issues/N on to the pull request when it is one). */
export const issueHref = (repo: string, n: number) => `https://github.com/${repo}/issues/${n}`;
export const commitHref = (repo: string, sha: string) => `https://github.com/${repo}/commit/${sha}`;

/** owner/name from a remote's address on GitHub (https, ssh or git@github.com:), or null. */
export function repoOfRemote(url: string | undefined): string | null {
  if (!url) return null;
  const m = /^(?:git@github\.com:|(?:https?|ssh|git):\/\/(?:[^@/]+@)?(?:www\.)?github\.com\/)([A-Za-z0-9-]{1,39})\/([A-Za-z0-9._-]{1,100}?)(?:\.git)?\/?$/.exec(url.trim());
  return m ? `${m[1]}/${m[2]}` : null;
}

/** A piece of text with GitHub's short forms in it: plain runs, and links. `n` alone (`#123`) is the project's
 *  repository's, filled in where the text is drawn (Markdown.svelte), and left plain where there is none. */
export type GhPiece = { t: 'text'; v: string } | { t: 'link'; href: string; v: string } | { t: 'num'; n: number; v: string };

const SHORT = new RegExp(`(${OWNER})/(${NAME})(?:#([1-9]\\d{0,8})|@([0-9a-f]{7,40}))|#([1-9]\\d{0,8})`, 'gi');
/** A short form starts where a word, a path or an address does not go on, and ends where no word goes on. */
const before = (c: string | undefined) => c === undefined || !/[\w./@#&:~+-]/.test(c);
const after = (c: string | undefined) => c === undefined || !/[\w-]/.test(c);

/** Splits text at GitHub's short forms. Text without `#` or `@` comes back whole at once. */
export function ghSplit(v: string): GhPiece[] {
  if (v.indexOf('#') < 0 && v.indexOf('@') < 0) return [{ t: 'text', v }];
  const out: GhPiece[] = [];
  let from = 0;
  SHORT.lastIndex = 0;
  for (let m: RegExpExecArray | null; (m = SHORT.exec(v)); ) {
    const s = m.index,
      e = s + m[0].length;
    if (!before(v[s - 1]) || !after(v[e])) {
      // Not at a start: the regex may still find one inside this match (`a.b/c#1` holds none, `x #1` does).
      SHORT.lastIndex = s + 1;
      continue;
    }
    let p: GhPiece | null = null;
    if (m[5]) p = { t: 'num', n: Number(m[5]), v: m[0] };
    else if (NOT_OWNERS.has(m[1].toLowerCase()) || !okName(m[2])) p = null;
    else if (m[3]) p = { t: 'link', href: issueHref(`${m[1]}/${m[2]}`, Number(m[3])), v: m[0] };
    else if (m[4]) p = { t: 'link', href: commitHref(`${m[1]}/${m[2]}`, m[4].toLowerCase()), v: m[0] };
    if (!p) continue;
    if (s > from) out.push({ t: 'text', v: v.slice(from, s) });
    out.push(p);
    from = e;
  }
  if (!out.length) return [{ t: 'text', v }];
  if (from < v.length) out.push({ t: 'text', v: v.slice(from) });
  return out;
}

/** The short name a page's header shows: `owner/repo #12`, `owner/repo @abc1234`, `owner/repo`. */
export function ghLabel(at: GhAt): string {
  if (at.n) return `${at.repo} #${at.n}`;
  if (at.sha) return `${at.repo} @${at.sha.slice(0, 7)}`;
  if (at.k === 'blob' || at.k === 'tree') return `${at.repo}${at.path ? ` · ${at.path}` : ''}`;
  return at.repo;
}
