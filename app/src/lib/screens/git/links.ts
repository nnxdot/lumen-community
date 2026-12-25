// PANELS-22: a link to one of the person's projects' pull requests, commits or issues on GitHub opens Lumen's own page
// for it, under the same setting as a local page's link (Open links in Lumen, preview/links.svelte.ts). Small and in
// the first script: the rule that reads a link and the click; the place itself loads when first opened.
import type { App } from '../../state/app.svelte';
import type { GitItem } from './repo.svelte';
import type { GitTab } from './words-git';

import { repoOfRemote } from './gh-ref';
export { repoOfRemote };

/** A project's GitHub repository: the one it was given, else its remote's. */
export function repoOfProject(app: App, pid: string): string | null {
  return app.project(pid)?.repo ?? repoOfRemote(app.git.get(pid)?.remote);
}

/** What a GitHub link names: its repository and its page there. */
export function readLink(href: string): { repo: string; tab: GitTab; item: GitItem } | null {
  const m = /^https:\/\/(?:www\.)?github\.com\/([A-Za-z0-9-]{1,39})\/([A-Za-z0-9._-]{1,100})\/(pull|commit|issues)\/([0-9a-f]{7,40}|\d{1,9})(?:[/?#].*)?$/i.exec(href);
  if (!m) return null;
  const repo = `${m[1]}/${m[2]}`;
  if (m[3] === 'pull' && /^\d+$/.test(m[4])) return { repo, tab: 'prs', item: { k: 'pr', n: Number(m[4]) } };
  if (m[3] === 'issues' && /^\d+$/.test(m[4])) return { repo, tab: 'issues', item: { k: 'issue', n: Number(m[4]) } };
  if (m[3] === 'commit' && /^[0-9a-f]{7,40}$/i.test(m[4])) return { repo, tab: 'history', item: { k: 'commit', id: m[4].toLowerCase() } };
  return null;
}

/** The project a link belongs to: the open thread's first, then any project of this computer with that repository. */
export function projectForLink(app: App, repo: string): string | null {
  const same = (pid: string) => repoOfProject(app, pid)?.toLowerCase() === repo.toLowerCase();
  const mine = app.shells.get(app.sel ?? '')?.projectId;
  if (mine && same(mine)) return mine;
  return app.projects.find((p) => same(p.id))?.id ?? null;
}

/** Opens the Repository place for a project, at a tab and an item. */
export async function openGit(app: App, projectId: string, opts: { threadId?: string; tab?: GitTab; item?: GitItem | null; watch?: boolean } = {}) {
  app.release();
  app.settingsTab = null;
  app.menu = false;
  app.sideOverlay = false;
  app.sheet = null;
  const [{ repoOf }, lazy] = await Promise.all([import('./repo.svelte'), import('../../state/lazy.svelte')]);
  const r = repoOf(app);
  r.open(projectId, opts);
  // Watch the pull request… from a thread: its page in Lumen, the watch asked at once.
  r.askWatch = !!opts.watch;
  app.view = 'git';
  void lazy.GitPlace.get();
}

/** A GitHub link clicked in a message (link-click.ts): Lumen's page for it when it is one of this computer's projects'
 *  (their remotes read first where the app does not know them yet), the browser otherwise. */
export async function openGitLink(app: App, href: string) {
  const at = readLink(href);
  let pid = at && projectForLink(app, at.repo);
  if (at && !pid) {
    await readRemotes(app);
    pid = projectForLink(app, at.repo);
  }
  if (at && pid) return void openGit(app, pid, { tab: at.tab, item: at.item });
  (await import('../../state/work.svelte')).openLink(href);
}

// A tab switch or another link can arrive while project matching is still in flight.
// Share that work and leave room for the GitHub request on machines with many checkouts.
const matching = new WeakMap<App, Promise<void>>();
export function readRemotes(app: App): Promise<void> {
  const pending = matching.get(app);
  if (pending) return pending;
  const todo = app.projects.filter((p) => p.isGit && !p.repo && !app.git.has(p.id));
  if (!todo.length) return Promise.resolve();
  const work = import('../../state/work.svelte').then(async ({ gitState }) => {
    const projects = todo.values();
    async function readNext() {
      for (const p of projects) {
        if (!app.git.has(p.id)) await gitState(app, { projectId: p.id });
      }
    }
    await Promise.all([readNext(), readNext()]);
  }).finally(() => matching.delete(app));
  matching.set(app, work);
  return work;
}

/** A thread's pull request opens in Lumen when its address is on the thread's project's own GitHub repository. */
export function prInLumen(app: App, projectId: string | undefined, url: string | undefined): boolean {
  if (!projectId || !url || !app.has('github')) return false;
  const at = readLink(url);
  return !!at && repoOfProject(app, projectId)?.toLowerCase() === at.repo.toLowerCase();
}
