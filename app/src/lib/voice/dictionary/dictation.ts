// r23-dictionary: the dictionary as dictation uses it, made from what the app holds now (on a phone, what its
// computer sent it): her words from the computer's settings, the agents with their models, the bots read so far, the
// computers, the projects, the threads with their branches and titles, and the open thread's file names, asked of the
// engine once in five minutes for each thread (`files.search` with no query: the shallowest 50). It is made again for
// each hearing, and again while she speaks when the file names come, so it is never older than what is on screen.
import type { App } from '../../state/app.svelte';
import { botsRead } from '../../bots/bots.svelte';
import { buildWords, hintsOf, type Entry, type Sources } from './words';
import { correct, matcher, type Matcher } from './correct';

/** The file names asked for: the engine's own limit for `files.search`. */
const FILES = 50;
const FILES_FRESH = 5 * 60_000;
const files = new Map<string, { at: number; paths: string[] }>();

/** What dictation is given for one hearing. */
export interface Dictation {
  /** The words given to the recogniser while it listens. */
  hints: string[];
  /** The heard words with the dictionary's spelling where it is sure. */
  correct(text: string): string;
  entries: Entry[];
}

/** The thread on screen, if any. */
function openThread(app: App): string | undefined {
  return app.detail?.id ?? app.sel ?? undefined;
}

export function sourcesOf(app: App, threadId?: string | null): Sources {
  const shells = app.peekShells(() => [...app.shells.values()]);
  return {
    own: app.settings?.dictionary ?? [],
    agents: app.agents.map((a) => ({ name: a.name, models: a.models })),
    bots: botsRead(app).map((b) => ({ name: b.name })),
    machines: app.machines.map((m) => ({ name: m.name })),
    projects: app.projects.map((p) => ({ name: p.name, branch: p.branch })),
    threads: shells.map((t) => ({ title: t.title, branch: t.branch, worktree: t.worktree, updatedAt: t.updatedAt })),
    files: (threadId && files.get(threadId)?.paths) || [],
    now: Date.now(),
  };
}

/** The open thread's file names, asked for when they are not fresh. */
async function readFiles(app: App, threadId: string): Promise<boolean> {
  const had = files.get(threadId);
  if (had && Date.now() - had.at < FILES_FRESH) return false;
  if (!app.has('mentions')) return false;
  try {
    const r = await app.engine.call('files.search', { threadId, query: '', limit: FILES });
    files.set(threadId, { at: Date.now(), paths: r.paths.slice(0, FILES) });
    return true;
  } catch {
    files.set(threadId, { at: Date.now(), paths: had?.paths ?? [] });
    return false;
  }
}

/** The dictionary for a hearing that starts now. */
export function dictation(app: App, threadId: string | null = openThread(app) ?? null): Dictation {
  let entries = buildWords(sourcesOf(app, threadId));
  let m: Matcher = matcher(entries);
  const d: Dictation = {
    hints: hintsOf(entries),
    correct: (t) => correct(t, m),
    entries,
  };
  if (threadId)
    void readFiles(app, threadId).then((fresh) => {
      if (!fresh) return;
      entries = buildWords(sourcesOf(app, threadId));
      m = matcher(entries);
      d.entries = entries;
    });
  return d;
}

/** How many words it knows by itself now (Settings says so). */
export function knownCount(app: App): number {
  return buildWords({ ...sourcesOf(app, openThread(app)), own: [] }).length;
}
