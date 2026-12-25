// Revert and stage from the review in the MockEngine (PROTOCOL.md, "Review: revert and stage"), as the engine does
// them: one file or one hunk put back, the files as they were kept first so `thread.restore.undo` brings them again,
// a `reverted` notice; a file or a hunk staged or unstaged, and what each file has staged. Loaded the first time one of
// these methods is called; nothing here touches a disk.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import { uid, type MockThread, type ReviewFileSpec } from './world';
import { linesOf } from './diff';

interface Inside {
  runs: Map<string, unknown>;
  now(): number;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  thread(id: string): MockThread;
  touch(t: MockThread, work?: boolean): void;
  notice(t: MockThread, n: P.NoticeKind, extra?: Partial<P.NoticeEntry>): void;
}

const clone = <T>(x: T): T => structuredClone(x);

function plain(p: string) {
  if (!p || p.startsWith('-') || p.startsWith('/') || p.startsWith('\\') || p.includes('\0') || p.split(/[/\\]/).some((c) => c === '..' || c === '')) throw new EngineError('bad-request', `not a path in the folder: ${p}`);
}
function busy(m: Inside, t: MockThread) {
  return m.runs.has(t.shell.id) || t.shell.run === 'working' || t.shell.run === 'waiting';
}
function fileOf(t: MockThread, path: string) {
  const f = t.files.find((x) => x.path === path);
  if (!f) throw new EngineError('not-found', 'the file has no changes');
  return f;
}
/** The file's hunks as [start, end) line ranges. */
function hunksOf(lines: P.DiffLine[]) {
  const out: [number, number][] = [];
  lines.forEach((l, i) => {
    if (l.kind !== 'hunk') return;
    if (out.length) out[out.length - 1][1] = i;
    out.push([i, lines.length]);
  });
  return out;
}
function counted(f: ReviewFileSpec, lines: P.DiffLine[]) {
  f.lines = lines;
  delete f.generated;
  f.add = lines.filter((l) => l.kind === 'add').length;
  f.del = lines.filter((l) => l.kind === 'del').length;
}
function changed(m: Inside, t: MockThread) {
  if (t.files.length) t.shell.change = { files: t.files.length, add: t.files.reduce((n, f) => n + f.add, 0), del: t.files.reduce((n, f) => n + f.del, 0) };
  else delete t.shell.change;
  m.emit('review', { threadId: t.shell.id });
  m.touch(t, false);
}
/** The hunk the params name, or a conflict when the file has changed since. */
function hunkAt(f: ReviewFileSpec, h: P.ReviewHunk) {
  const lines = linesOf(f);
  const hs = hunksOf(lines);
  const r = hs[h.index];
  if (!r || lines[r[0]].text !== h.header) throw new EngineError('conflict', 'the file changed since; look at it again');
  return { lines, range: r, count: hs.length };
}

export function handle(m: Inside, method: string, p: Record<string, unknown>): unknown {
  const t = m.thread(p.threadId as string);
  const path = String(p.path ?? '');
  plain(path);
  if (busy(m, t)) throw new EngineError('conflict', 'the thread is working');
  const f = fileOf(t, path);
  const h = p.hunk as P.ReviewHunk | undefined;
  const hunked = !f.binary && (f.status ?? 'modified') !== 'added' && f.status !== 'deleted';
  if (method === 'review.revert') {
    const at = h && hunked ? hunkAt(f, h) : null;
    if (h && !hunked && h.index !== 0) throw new EngineError('conflict', 'the file changed since; look at it again');
    if ((t as MockThread & { revertFails?: string }).revertFails) throw new EngineError('conflict', (t as MockThread & { revertFails?: string }).revertFails!);
    const noticeId = uid('e');
    const r: P.Restore = { id: uid('r'), at: m.now(), checkpoint: uid('cp').padEnd(40, '0'), entryId: noticeId, undone: false };
    (t.cps ??= new Map()).set(r.id, clone(t.files));
    (t.restores ??= []).push(r);
    if (t.restores.length > 20) t.restores.shift();
    if (at && at.count > 1) {
      counted(f, [...at.lines.slice(0, at.range[0]), ...at.lines.slice(at.range[1])]);
      f.viewed = false;
    } else t.files = t.files.filter((x) => x !== f);
    m.notice(t, 'reverted', { id: noticeId, restoreId: r.id, detail: path });
    m.emit('entries.reset', { threadId: t.shell.id });
    changed(m, t);
    return { restore: r };
  }
  // review.stage
  const un = !!p.unstage;
  const spec = f as ReviewFileSpec & { staged?: 'all' | 'part'; stagedHunks?: number[] };
  if (h && hunked) {
    const at = hunkAt(f, h);
    const set = new Set(spec.stagedHunks ?? (spec.staged === 'all' ? [...Array(at.count).keys()] : []));
    if (!un && set.has(h.index)) throw new EngineError('conflict', 'part of that change is staged already');
    if (un && !set.has(h.index)) throw new EngineError('conflict', 'that change is not staged as it is shown');
    if (un) set.delete(h.index);
    else set.add(h.index);
    spec.stagedHunks = [...set];
    spec.staged = set.size === 0 ? undefined : set.size === at.count ? 'all' : 'part';
  } else {
    delete spec.stagedHunks;
    spec.staged = un ? undefined : 'all';
  }
  if (!spec.staged) delete spec.staged;
  // The index changed, not the files: the counts stay.
  m.emit('review', { threadId: t.shell.id });
  m.touch(t, false);
  return {};
}

/** What of each hunk on a page of review.lines is staged, as the engine says it (`at`: the hunk line's place). */
export function stagedOf(f: ReviewFileSpec, from: number, lines: P.DiffLine[]): { at: number; staged: 'all' | 'part' }[] {
  if (!f.staged) return [];
  const all = linesOf(f);
  let n = all.slice(0, from).filter((l) => l.kind === 'hunk').length;
  const out: { at: number; staged: 'all' | 'part' }[] = [];
  lines.forEach((l, i) => {
    if (l.kind !== 'hunk') return;
    if (!f.stagedHunks || f.stagedHunks.includes(n)) out.push({ at: i, staged: 'all' });
    n++;
  });
  return out;
}
