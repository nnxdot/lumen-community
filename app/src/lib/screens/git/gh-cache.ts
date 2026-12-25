// GitHub reads are shared by a link, its panel, and the tabs inside it.
// Keep results within the engine and sign-in that produced them.
import type { App } from '../../state/app.svelte';
import type { Methods } from '../../protocol/types';
import { projectForLink } from './links';
import type { GhAt } from './gh-url';

type M = 'gh.pr' | 'gh.issue' | 'gh.repo' | 'gh.prs' | 'gh.issues';
type Cache = {
  kept: Map<string, { at: number; v: unknown }>;
  going: Map<string, Promise<unknown>>;
};
const sessions = new WeakMap<App['engine'], Cache>();
export const GH_PAGE = 20;
const QUIET = 20_000;
const MAX_PAGES = 48;

function cacheFor(app: App): Cache {
  const engine = app.engine;
  const found = sessions.get(engine);
  if (found) return found;
  const cache: Cache = { kept: new Map(), going: new Map() };
  sessions.set(engine, cache);
  engine.listen((f) => {
    if (f.event === 'github') {
      cache.kept.clear();
      cache.going.clear();
    }
  });
  return cache;
}

/** Serve a previous read immediately, then update the open view if a background read changed it.
 *  A write's follow-up read supersedes any request that was already in flight. */
export function ghGet<K extends M>(app: App, m: K, params: Methods[K]['params'], fresh = false, update?: (v: Methods[K]['reply']) => void): Promise<Methods[K]['reply']> {
  type R = Methods[K]['reply'];
  const { kept, going } = cacheFor(app);
  const key = `${m}|${JSON.stringify(params)}`;
  if (fresh) kept.delete(key);
  const hit = kept.get(key);
  if (hit && Date.now() - hit.at <= QUIET) return Promise.resolve(hit.v as R);
  let pending = fresh ? undefined : going.get(key) as Promise<R> | undefined;
  if (!pending) {
    const request = app.engine.call(m, params).then((v) => {
      if (going.get(key) === request) {
        kept.delete(key);
        if (kept.size >= MAX_PAGES) kept.delete(kept.keys().next().value!);
        kept.set(key, { at: Date.now(), v });
      }
      return v;
    }).finally(() => {
      if (going.get(key) === request) going.delete(key);
    });
    going.set(key, request);
    pending = request;
  }
  if (!hit) return pending;
  void pending.then((v) => {
    if (update && kept.get(key)?.v === v && JSON.stringify(hit.v) !== JSON.stringify(v)) update(v);
  }).catch(() => {});
  return Promise.resolve(hit.v as R);
}

export const ghWarm = <K extends M>(app: App, m: K, params: Methods[K]['params']) => void ghGet(app, m, params).catch(() => {});

/** Start a known destination while its UI loads. Only commits depend on a checkout. */
export function warmPage(app: App, at: Pick<GhAt, 'repo' | 'k' | 'n'>) {
  const projectId = projectForLink(app, at.repo);
  const place = projectId ? { projectId } : { repo: at.repo };
  if (at.k === 'prs' || at.k === 'issues') {
    ghWarm(app, at.k === 'prs' ? 'gh.prs' : 'gh.issues', { ...place, state: 'open', limit: GH_PAGE });
  } else if (at.k === 'pr' || at.k === 'issue') {
    if (at.n) ghWarm(app, at.k === 'pr' ? 'gh.pr' : 'gh.issue', { ...place, number: at.n });
  } else if (at.k !== 'commit') ghWarm(app, 'gh.repo', place);
}
