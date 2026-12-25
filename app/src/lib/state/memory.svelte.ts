import { confirmResult } from '../screens/thread/confirmation';
// A project's memory (docs/MEMORY.md): what the screens do with it. Loaded with them, never in the first page. The
// memory itself is kept in mem(app).memories, as its events say; each change here waits for the engine's answer.
import { SvelteMap } from 'svelte/reactivity';
import { App } from './app.svelte';
import type * as P from '../protocol/types';
import { EngineError } from '../protocol/types';
import { WM } from '../words-memory';

/** What the memory's screens keep for one app: each project's memory once asked for, kept as its events say (this
 *  module listens to the engine itself, so the first page carries nothing for it), and the project Settings shows. */
class Store {
  readonly memories = new SvelteMap<string, P.ProjectMemory>();
  /** The project whose memory Settings shows (its tab 'memory'). */
  project = $state<string | null>(null);
}
const stores = new WeakMap<App, Store>();
export function mem(app: App): Store {
  let s = stores.get(app);
  if (!s) {
    const st = (s = new Store());
    stores.set(app, st);
    app.engine.listen((f) => {
      if (f.event === 'memory') apply(app, st, f.data);
    });
  }
  return s;
}

/** A `memory` event: what changed, applied to a memory this app holds; one it does not hold is left to memory.get. */
function apply(app: App, st: Store, c: P.MemoryChange) {
  const m = st.memories.get(c.projectId);
  if (!m) return;
  let notes = m.notes;
  if (c.note) {
    const i = notes.findIndex((n) => n.id === c.note!.id);
    notes = i < 0 ? [...notes, c.note] : notes.map((n, k) => (k === i ? c.note! : n));
  }
  if (c.gone) notes = notes.filter((n) => n.id !== c.gone);
  if (c.order) {
    const by = new Map(notes.map((n) => [n.id, n]));
    notes = c.order.map((id) => by.get(id)).filter((n): n is P.MemoryNote => !!n);
  }
  st.memories.set(c.projectId, { ...m, on: c.on, given: c.given, notes });
  // Out of step (an event missed while away): read it again.
  if (notes.length !== c.count) void loadMemory(app, c.projectId);
}

/** Settings, Projects, a project's memory. */
export function openMemory(app: App, projectId: string) {
  app.openSettings('projects');
  mem(app).project = projectId;
  app.settingsTab = 'memory';
}

/** While the memory shows, Back (Esc, a phone's back) goes to the projects' list first: the app's own back() is
 *  shadowed for as long as the part is on screen, so the first page carries nothing for it. Returns the undo. */
export function backToProjects(app: App): () => void {
  const back = () => {
    if (app.settingsTab === 'memory' && !app.menu && !app.sheet) app.settingsTab = 'projects';
    else App.prototype.back.call(app);
  };
  Object.defineProperty(app, 'back', { value: back, configurable: true, writable: true });
  return () => {
    delete (app as unknown as { back?: unknown }).back;
  };
}

/** Reads a project's memory, once or again. */
export async function loadMemory(app: App, projectId: string): Promise<P.ProjectMemory | null> {
  try {
    const r = await app.engine.call('memory.get', { projectId });
    mem(app).memories.set(projectId, r.memory);
    return r.memory;
  } catch (e) {
    app.fail(e);
    return null;
  }
}

export async function setMemoryOn(app: App, projectId: string, on: boolean) {
  try {
    const r = await app.engine.call('memory.set', { projectId, on });
    mem(app).memories.set(projectId, r.memory);
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}

function why(e: unknown) {
  if (e instanceof EngineError && e.code === 'conflict') return WM.full;
  if (e instanceof EngineError && e.code === 'bad-request') return WM.tooLong;
  return null;
}

/** Adds a note (no id) or changes one. Says what went wrong in words. */
export async function putNote(app: App, p: P.Params<'memory.put'>, said?: string) {
  try {
    const r = await app.engine.call('memory.put', p);
    if (said) app.say(said);
    return r.note;
  } catch (e) {
    const w = why(e);
    if (w) app.say(w);
    else app.fail(e);
    return null;
  }
}

export async function removeNote(app: App, projectId: string, id: string) {
  try {
    await app.engine.call('memory.remove', { projectId, id });
    app.say(WM.removed);
  } catch (e) {
    app.fail(e);
  }
}

/** Moves a note one place up or down. */
export async function moveNote(app: App, projectId: string, id: string, d: number) {
  const m = mem(app).memories.get(projectId);
  if (!m) return;
  const ids = m.notes.map((n) => n.id);
  const i = ids.indexOf(id);
  const j = i + d;
  if (i < 0 || j < 0 || j >= ids.length) return;
  [ids[i], ids[j]] = [ids[j], ids[i]];
  // At once on screen; the engine's event says the same a moment later.
  mem(app).memories.set(projectId, { ...m, notes: ids.map((x) => m.notes.find((n) => n.id === x)!) });
  try {
    await app.engine.call('memory.order', { projectId, ids });
  } catch (e) {
    mem(app).memories.set(projectId, m);
    app.fail(e);
  }
}

/** Saves or dismisses an agent's offer; `text` when the person changed it first. */
export async function answerOffer(app: App, threadId: string, entryId: string, offerId: string, save: boolean, text?: string) {
  try {
    await app.engine.call('memory.offer', { threadId, entryId, offerId, save, ...(text !== undefined ? { text } : {}) });
    if (save) {
      const pid = app.shells.get(threadId)?.projectId;
      const m = pid ? mem(app).memories.get(pid) : undefined;
      const name = app.project(pid)?.name ?? '';
      if (m && !m.on) app.say(WM.savedOff(name));
      else confirmResult(app, threadId, offerId, WM.saved);
    }
    return true;
  } catch (e) {
    const w = why(e);
    if (w) app.say(w);
    else app.fail(e);
    return false;
  }
}

/** `/remember <text>` and Remember this: a note by the person, in the thread's project, with the thread's id. */
export async function remember(app: App, threadId: string, text: string) {
  const pid = app.shells.get(threadId)?.projectId;
  const project = app.project(pid);
  if (!pid || !project) return void app.say(WM.noProject);
  const m = mem(app).memories.get(pid) ?? (await loadMemory(app, pid));
  return putNote(app, { projectId: pid, text, threadId }, m && !m.on ? WM.savedOff(project.name) : WM.rememberedIn(project.name));
}

/** Switches a thread on or off its project's memory. */
export async function setThreadMemory(app: App, threadId: string, on: boolean) {
  try {
    await app.engine.call('thread.update', { id: threadId, memory: on });
  } catch (e) {
    app.fail(e);
  }
}

/** What "Remember this" puts in the dialog: the text selected in that message, or its first lines. */
export function rememberText(e: P.UserEntry | P.AgentEntry, el?: Element | null): string {
  const sel = typeof window !== 'undefined' ? window.getSelection() : null;
  const picked = sel && !sel.isCollapsed && el && sel.anchorNode && el.contains(sel.anchorNode) ? sel.toString().trim() : '';
  if (picked) return [...picked].slice(0, 2000).join('');
  const lines = e.text.split('\n').filter((l) => l.trim());
  return [...lines.slice(0, 3).join('\n')].slice(0, 2000).join('');
}
