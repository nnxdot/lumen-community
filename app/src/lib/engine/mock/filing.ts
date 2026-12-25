// Round 9 in the MockEngine (PROTOCOL-2.md, "Archive, tags and folders"): archive, tags and folders on thread.update,
// folder.rename, and Settings' autoArchive with the engine's rule. Loaded the first time one of them is used, so the
// browser's first script does not carry it. It behaves as lumen-engine's filing.rs does; the clock's afterDays is
// looked at when a thread is left or marked done and when the rule changes (the stand-in keeps no timer).
import type * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { MockThread, World } from './world';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  now(): number;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
}
type Kept = MockThread & { seenAt?: number; unarchivedAt?: number };

const bad = (m: string) => new EngineError('bad-request', m);
const DAY = 86_400_000;

/** A tag as kept: lower case, no '#', spaces as dashes. */
export const tagOf = (t: string) => t.trim().replace(/^#+|#+$/g, '').trim().toLowerCase().split(/\s+/).filter(Boolean).join('-');

/** thread.update's filing fields: checked first, so a refusal changes nothing. */
export function update(m: Inside, t: MockThread, q: P.ThreadUpdateParams) {
  const s = t.shell;
  let tags: string[] | undefined;
  if (q.tags) {
    tags = [];
    for (const x of q.tags.map(tagOf)) if (x && !tags.includes(x)) tags.push(x);
    if (tags.length > 12 || tags.some((x) => [...x].length > 40)) throw bad('tags');
  }
  const folder = q.folder === undefined ? undefined : q.folder.trim();
  if (folder && [...folder].length > 40) throw bad('folder');
  if (folder && !s.projectId) throw bad("folder: only a project's threads go in folders");
  if (q.archived && !s.archived && (s.run === 'working' || s.run === 'waiting')) throw new EngineError('conflict', 'it can be archived once its agent has finished');
  if (q.archived !== undefined && q.archived !== !!s.archived) {
    if (q.archived) s.archived = true;
    else {
      delete s.archived;
      (t as Kept).unarchivedAt = m.now();
    }
  }
  if (tags) {
    if (tags.length) s.tags = tags;
    else delete s.tags;
  }
  if (folder !== undefined) {
    if (folder) s.folder = folder;
    else delete s.folder;
  }
}

export function folderRename(m: Inside, p: P.Params<'folder.rename'>) {
  const to = p.to.trim();
  const hit = [...m.threads.values()].filter((t) => t.shell.projectId === p.projectId && t.shell.folder === p.name.trim());
  if (!hit.length) throw new EngineError('not-found', 'no such folder');
  for (const t of hit) {
    if (to) t.shell.folder = to;
    else delete t.shell.folder;
    m.emit('shell', { thread: t.shell });
  }
  return { count: hit.length };
}

/** A device left it: its reply was seen. */
export function seen(m: Inside, t: MockThread) {
  (t as Kept).seenAt = m.now();
  due(m);
}

export function finishable(t: Kept, merged: boolean) {
  const s = t.shell;
  return !t.draft?.trim() && !s.archived && !s.pinned && !s.done && !s.snoozedUntil && !s.sideOf && !s.agentWait && !s.waitingOn &&
    !s.queued && !t.queue.length && !s.scheduleId && !s.attention.pendingId && s.run === 'idle' &&
    (s.attention.kind === 'finished' || (merged && s.attention.kind === 'review')) &&
    (t.unarchivedAt === undefined || t.unarchivedAt < s.updatedAt);
}

/** Archives what the rule says is done with (the engine's rule, filing.rs). */
export function due(m: Inside) {
  const rule = m.w.settings?.autoArchive;
  const days = m.w.settings?.autoDone?.days;
  if ((!rule || rule.when === 'off') && !days) return;
  const now = m.now();
  for (const t of m.threads.values() as Iterable<Kept>) {
    const s = t.shell;
    const finished = ['finished', 'review', 'failure', 'stopped'].includes(s.attention.kind);
    if (s.archived || s.pinned || !finished || s.run === 'working' || s.run === 'waiting' || t.queue.length || s.snoozedUntil || !t.entries.length) continue;
    if (t.unarchivedAt !== undefined && t.unarchivedAt >= s.updatedAt) continue;
    if (days && now - s.updatedAt >= days * DAY && finishable(t, false)) {
      s.done = true;
      t.doneAt = now;
      m.emit('shell', { thread: s });
    }
    if (!rule || rule.when === 'off') continue;
    const ok = rule.when === 'whenDone' ? Math.max(t.seenAt ?? -1, t.doneAt ?? -1) >= s.attention.at : now - s.updatedAt >= rule.days * DAY;
    if (!ok) continue;
    s.archived = true;
    m.emit('shell', { thread: s });
  }
}
