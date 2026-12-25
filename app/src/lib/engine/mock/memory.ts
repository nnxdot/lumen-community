// A project's memory in the MockEngine (docs/MEMORY.md): memory.get, set, put, remove, order and offer, as lumen-engine
// does them. Loaded the first time one is called, so the browser's first script does not carry it. Each data set's
// memory is made here the first time it is asked for: the demo's has a few notes, the worst's 200 long ones in three
// scripts, the others none.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import { MEMORY, memoryBlock, noteText } from '../../memory-text';
import { uid } from './world';
import type { World, MockThread } from './world';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
}

interface Rec {
  on: boolean;
  notes: P.MemoryNote[];
  origin?: string;
}

const bad = (m: string) => new EngineError('bad-request', m);
const H = 3_600_000;

/** Which data set a world is, from its projects (sets.ts gives it no name). */
function setOf(w: World): 'demo' | 'worst' | null {
  if (w.projects.some((p) => p.id === 'p-lumen' && p.name === 'lumen')) return 'demo';
  if (w.projects[0]?.name.startsWith('lumen-relay-staging')) return 'worst';
  return null;
}

function seed(w: World, pid: string): Rec {
  const now = Date.now();
  // The first project by the list's order, as Settings and the scenes find it.
  const first = [...w.projects].sort((a, b) => a.order - b.order)[0]?.id;
  if (setOf(w) === 'demo' && pid === 'p-lumen')
    return {
      on: true,
      origin: 'github.com/example/lumen',
      notes: [
        { id: 'mn-d1', text: 'Use pnpm, never npm.', on: true, by: 'person', at: now - 30 * 24 * H },
        { id: 'mn-d2', text: 'The release branch is `stable`. Never push to `main` by hand.', on: true, by: 'person', at: now - 21 * 24 * H, changedAt: now - 3 * 24 * H },
        { id: 'mn-d3', text: 'Run `./gradlew :shared:desktopTest --rerun` before saying the desktop tests pass; without `--rerun` a cached pass can read as a run.', on: true, by: 'agent', agentId: 'claude', threadId: 't-paged', at: now - 6 * 24 * H },
        { id: 'mn-d4', text: 'Write commit messages as plain sentences. No co-author lines.', on: true, by: 'person', at: now - 2 * 24 * H },
        { id: 'mn-d5', text: 'The relay is deployed by hand from a tagged commit.', on: false, by: 'person', at: now - 40 * 24 * H },
      ],
    };
  if (setOf(w) === 'worst' && pid === first) {
    const scripts = [
      (i: number) => `Note ${i}. Read this before you change the upload code: ${'the timer must be awaited, and the retry waits with full jitter up to thirty seconds. '.repeat(22)}`.slice(0, MEMORY.noteChars),
      (i: number) => `ملاحظة ${i}: استخدم pnpm دائمًا وليس npm، ولا ترفع أي شيء إلى الفرع الرئيسي يدويًا. `.repeat(3),
      (i: number) => `メモ ${i}：リリースブランチは \`stable\` です。\nmain に直接プッシュしないでください。`,
      (i: number) => `https://example.invalid/a-very-long-address-with-no-spaces-at-all/${'segment-'.repeat(30)}${i}`,
    ];
    const notes: P.MemoryNote[] = [];
    for (let i = 0; i < MEMORY.notes; i++)
      notes.push({
        id: `mn-w${i}`,
        text: scripts[i % scripts.length](i + 1),
        on: i % 7 !== 3,
        by: i % 5 === 0 ? 'agent' : 'person',
        ...(i % 5 === 0 ? { agentId: i % 10 === 0 ? 'acp:fox' : 'claude', threadId: 't-relay' } : {}),
        at: now - (MEMORY.notes - i) * H,
      });
    return { on: true, notes, origin: 'github.com/aleksandra-wiśniewska-long-organisation-name/lumen-relay-staging-eu-west-2' };
  }
  return { on: false, notes: [] };
}

function rec(w: World, pid: string): Rec {
  if (!w.projects.some((p) => p.id === pid)) throw new EngineError('not-found', 'no such project');
  const all = ((w as { memories?: Record<string, Rec> }).memories ??= {});
  return (all[pid] ??= seed(w, pid));
}

/** The memory as the protocol sends it. */
export function memoryOf(w: World, pid: string): P.ProjectMemory {
  const r = rec(w, pid);
  const b = memoryBlock(r.notes);
  const first = [...w.projects].sort((a, b) => a.order - b.order)[0]?.id;
  const files = setOf(w) === 'demo' && pid === 'p-lumen' ? ['AGENTS.md', 'CLAUDE.md'] : setOf(w) === 'worst' && pid === first ? ['AGENTS.md', 'CLAUDE.md', 'GEMINI.md'] : [];
  return {
    projectId: pid,
    on: r.on,
    notes: r.notes.map((n) => ({ ...n })),
    given: { notes: b.ids.length, bytes: new TextEncoder().encode(b.block).length, left: b.left },
    files,
    ...(r.origin ? { origin: r.origin } : {}),
  };
}

function text(raw: unknown): string {
  if (typeof raw !== 'string') throw bad('text');
  const t = noteText(raw);
  if ('error' in t) throw bad(t.error);
  return t.text;
}

export function handle(m: Inside, method: P.Method, p: Record<string, unknown>): unknown {
  const w = m.w;
  // What changed, never the whole memory (MEMORY.md, "Event").
  const changed = (pid: string, d: { note?: P.MemoryNote; gone?: string; order?: true } = {}) => {
    const x = memoryOf(w, pid);
    m.emit('memory', { projectId: pid, on: x.on, given: x.given, count: x.notes.length, ...(d.note ? { note: { ...d.note } } : {}), ...(d.gone ? { gone: d.gone } : {}), ...(d.order ? { order: x.notes.map((n) => n.id) } : {}) });
  };
  switch (method) {
    case 'memory.get':
      return { memory: memoryOf(w, p.projectId as string) };
    case 'memory.set': {
      const r = rec(w, p.projectId as string);
      r.on = !!p.on;
      changed(p.projectId as string);
      return { memory: memoryOf(w, p.projectId as string) };
    }
    case 'memory.put': {
      const pid = p.projectId as string;
      const t = p.text === undefined ? undefined : text(p.text);
      const r = rec(w, pid);
      let note: P.MemoryNote;
      if (!p.id) {
        if (t === undefined) throw bad('a new note needs text');
        if (r.notes.length >= MEMORY.notes) throw new EngineError('conflict', 'full');
        note = { id: uid('mn'), text: t, on: p.on === undefined ? true : !!p.on, by: 'person', ...(p.threadId ? { threadId: p.threadId as string } : {}), at: Date.now() };
        r.notes.push(note);
      } else {
        const n = r.notes.find((x) => x.id === p.id);
        if (!n) throw new EngineError('not-found', 'no such note');
        if (t !== undefined && t !== n.text) {
          n.text = t;
          n.changedAt = Date.now();
        }
        if (p.on !== undefined) n.on = !!p.on;
        note = n;
      }
      changed(pid, { note });
      return { note: { ...note } };
    }
    case 'memory.remove': {
      const r = rec(w, p.projectId as string);
      const before = r.notes.length;
      r.notes = r.notes.filter((n) => n.id !== p.id);
      if (r.notes.length === before) throw new EngineError('not-found', 'no such note');
      changed(p.projectId as string, { gone: p.id as string });
      return {};
    }
    case 'memory.order': {
      const r = rec(w, p.projectId as string);
      const ids = p.ids as string[];
      if (ids.length !== r.notes.length || new Set(ids).size !== ids.length || !ids.every((i) => r.notes.some((n) => n.id === i))) throw bad('ids');
      r.notes = ids.map((i) => r.notes.find((n) => n.id === i)!);
      changed(p.projectId as string, { order: true });
      return {};
    }
    case 'memory.offer': {
      const t = m.threads.get(p.threadId as string);
      if (!t) throw new EngineError('not-found', 'no such thread');
      const e = t.entries.find((x) => x.id === p.entryId);
      if (!e || e.type !== 'agent') throw new EngineError('not-found', 'no such reply');
      const o = e.offers?.find((x) => x.id === p.offerId);
      if (!o) throw new EngineError('not-found', 'no such offer');
      if (o.state !== 'offered') throw new EngineError('conflict', 'answered');
      let note: P.MemoryNote | undefined;
      if (p.save) {
        const pid = t.shell.projectId;
        if (!pid) throw new EngineError('conflict', 'no project');
        const r = rec(w, pid);
        if (r.notes.length >= MEMORY.notes) throw new EngineError('conflict', 'full');
        note = { id: uid('mn'), text: p.text === undefined ? text(o.text) : text(p.text), on: true, by: 'agent', agentId: e.agentId, threadId: t.shell.id, at: Date.now() };
        r.notes.push(note);
        o.state = 'saved';
        o.noteId = note.id;
        changed(pid, { note });
      } else o.state = 'dismissed';
      m.emit('entry', { threadId: t.shell.id, entry: structuredClone(e) });
      return note ? { note } : {};
    }
  }
  throw bad(method);
}
