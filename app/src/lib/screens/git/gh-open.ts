// Round 16, lane ghlinks: a GitHub link opened away from a thread on a computer (the Repository's own pages, a card,
// Settings), and a GitHub page in a window of its own. Loaded when such a link is first pressed.
import type { App } from '../../state/app.svelte';
import type { GhAt } from './gh-ref';
import { openLink } from '../../state/link';

/** One of this computer's projects' opens in its Repository, as before round 16; any other in a window of its own
 *  (a new tab in a browser), and where there can be none (a computer reached from another), in the browser. */
export async function openAway(app: App, at: GhAt) {
  const { projectForLink, readRemotes, openGit } = await import('./links');
  let pid = projectForLink(app, at.repo);
  if (!pid) {
    await readRemotes(app);
    pid = projectForLink(app, at.repo);
  }
  if (pid && at.k === 'pr') return openGit(app, pid, { tab: 'prs', item: { k: 'pr', n: at.n! } });
  if (pid && at.k === 'issue') return openGit(app, pid, { tab: 'issues', item: { k: 'issue', n: at.n! } });
  if (pid && at.k === 'commit') return openGit(app, pid, { tab: 'history', item: { k: 'commit', id: at.sha! } });
  if (pid && at.k === 'repo') return openGit(app, pid, { item: null });
  const { canOwnWindow, openOwnWindow } = await import('../side/side.svelte');
  if (canOwnWindow(app)) return openOwnWindow(app, 'gh', ghWindowId(at.href), ghTitle(at));
  openLink(at.href);
}

/** A window of its own carries its link as hex (a window's id keeps only letters, digits, - and _). */
export function ghWindowId(href: string): string {
  return [...new TextEncoder().encode(href)].map((b) => b.toString(16).padStart(2, '0')).join('');
}
export function ghWindowHref(id: string): string | null {
  if (!/^(?:[0-9a-f]{2}){1,2048}$/.test(id)) return null;
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(new Uint8Array(id.match(/../g)!.map((h) => parseInt(h, 16))));
  } catch {
    return null;
  }
}
export function ghTitle(at: GhAt): string {
  return at.n ? `${at.repo} #${at.n}` : at.sha ? `${at.repo} @${at.sha.slice(0, 7)}` : at.repo;
}
