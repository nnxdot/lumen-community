// Side chats and second opinions in the app (PROTOCOL-2.md, "Side chats and second opinions"; THREAD-28, THREAD-29,
// PANELS-52), and sharing a thread or a reply out (THREAD-31, PLATFORM-24). Loaded with the thread's screen, never in
// the first script.
//
// - Each app keeps, for the threads it has asked about, their side threads (`side.list`), kept current by the engine's
//   `side` and `side.gone` events, which come while the thread they are beside is open.
// - A side thread's conversation is a ThreadView of its own, opened on the engine while something shows it (the pane, a
//   second opinion's card) and closed when the last one goes; its events are routed to it here, since the app's own
//   routing knows only the thread on screen.
import { soundForChange } from '../../notify/sounds.svelte';
import { offeredOn } from '../../state/machine-agents.svelte';
import { untrack } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import type * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { App } from '../../state/app.svelte';
import { ThreadView } from '../../state/thread.svelte';
import { THREAD_TAIL } from '../../state/thread-keep';
import { inTauri } from '../../engine/in-tauri';
import { sidePane } from './pane.svelte';
import { WSD } from './words-side';

type Held = { v: ThreadView; n: number; generation: number; reading: boolean; missing?: string };

export function hasReplyActivity(view: ThreadView) {
  const last = view.lastAgent;
  return !!last && (!!last.text.trim() || !!last.steps.length || !!last.plan);
}

export class Sides {
  /** By the thread they are beside, oldest first. */
  readonly byOwner = new SvelteMap<string, P.ThreadShell[]>();
  private asked = new Set<string>();
  private reads = new Map<string, Set<string>>();
  private held = new Map<string, Held>();
  private off: (() => void)[] = [];
  private was = 'open';
  constructor(readonly app: App) {
    this.off.push(app.engine.listen((f) => this.onEvent(f)));
    this.off.push(
      app.engine.onStatus((s) => {
        // After a reconnect the engine sends nothing for what was open: open it again, and ask again what each has.
        if (s === 'open' && this.was !== 'open') this.again();
        this.was = s;
      }),
    );
  }
  dispose() {
    this.off.forEach((f) => f());
    for (const [id, h] of this.held) {
      h.v.closed = true;
      void this.app.engine.threadClose({ id }).catch(() => {});
    }
    this.held.clear();
  }

  shell(id: string | null | undefined): P.ThreadShell | undefined {
    if (!id) return undefined;
    for (const list of this.byOwner.values()) {
      const s = list.find((x) => x.id === id);
      if (s) return s;
    }
    return undefined;
  }
  /** The thread's newest side chat. */
  chatOf(owner: string) {
    return this.chatsOf(owner)[0];
  }
  /** R29 (138): the thread's side chats, the newest first (five at most are kept). */
  chatsOf(owner: string) {
    return (this.byOwner.get(owner) ?? []).filter((s) => s.sideOf?.kind === 'chat').sort((a, b) => b.createdAt - a.createdAt);
  }
  opinionsOf(owner: string, entryId: string) {
    return (this.byOwner.get(owner) ?? []).filter((s) => s.sideOf?.kind === 'opinion' && s.sideOf.entryId === entryId);
  }

  /** What the thread has beside it, asked once (then kept current by events). */
  load(owner: string, reopen = false) {
    if (this.asked.has(owner) || !this.app.has('side-chats')) return;
    this.asked.add(owner);
    // A side.open, helper snapshot or removal may arrive while side.list is in flight.
    // Keep those newer decisions, including a thread that wasn't in the list yet.
    const changed = new Set<string>();
    this.reads.set(owner, changed);
    this.app.engine.call('side.list', { threadId: owner }).then(
      (r) => {
        if (this.reads.get(owner) !== changed) return;
        this.reads.delete(owner);
        const newer = (this.byOwner.get(owner) ?? []).filter(side => changed.has(side.id));
        this.byOwner.set(owner, [...r.sides.filter(side => !changed.has(side.id)), ...newer].sort((a, b) => a.createdAt - b.createdAt));
        // A linked computer reindexes side ids on side.list after a link reset.
        for (const side of r.sides) {
          const h = this.held.get(side.id);
          if (h && (reopen || h.v.error)) void this.openOn(h);
        }
      },
      () => {
        if (this.reads.get(owner) !== changed) return;
        this.reads.delete(owner);
        this.asked.delete(owner);
      },
    );
  }

  put(s: P.ThreadShell) {
    const owner = s.sideOf?.threadId;
    if (!owner) return;
    this.reads.get(owner)?.add(s.id);
    const list = [...(this.byOwner.get(owner) ?? [])];
    const i = list.findIndex((x) => x.id === s.id);
    if (i < 0) list.push(s);
    else list[i] = s;
    this.byOwner.set(owner, list);
  }
  private drop(owner: string, id: string) {
    this.reads.get(owner)?.add(id);
    const list = this.byOwner.get(owner);
    if (list) this.byOwner.set(owner, list.filter((x) => x.id !== id));
    if (sidePane.side === id) sidePane.side = null;
    const h = this.held.get(id);
    if (h) h.v.closed = true;
  }

  private onEvent(f: P.EventFrame) {
    if (f.event === 'side') {
      const next = f.data.side;
      const prev = this.byOwner.get(f.data.threadId)?.find(s => s.id === next.id);
      if (this.app.status === 'open') soundForChange(prev, next);
      return this.put(next);
    }
    if (f.event === 'side.gone') return this.drop(f.data.threadId, f.data.id);
    const tid = (f.data as { threadId?: string }).threadId;
    if (!tid) return;
    const h = this.held.get(tid);
    if (f.event === 'entries.reset') {
      // ThreadView's default reset reopens the main selection, even for a side id.
      if (h) void this.openOn(h);
      else if (this.asked.delete(tid)) this.load(tid, true);
      return;
    }
    if (!h) return;
    // Deltas can follow an empty open or a missed entry event on a linked computer.
    // A snapshot already includes the lost bytes. Replaying the delta would duplicate them.
    if (f.event === 'entry.text' || f.event === 'step' || f.event === 'step.output') {
      const entry = f.data.entryId;
      if (!h.v.loaded || (h.v.lastAgent?.id !== entry && !h.v.entries.some(e => e.id === entry))) {
        if (h.reading) h.missing = entry;
        else if (h.missing !== entry) {
          h.missing = entry;
          void this.openOn(h);
        }
        return;
      }
    }
    h.v.onEvent(f);
  }

  /** A side thread's conversation, opened while something shows it. */
  hold(id: string, pane = false): ThreadView {
    const h = this.held.get(id);
    if (h) {
      h.n++;
      // A helper strip may have tried before its side id was routable. Opening
      // the pane should retry that read, without subscribing the strip to errors.
      if (untrack(() => !h.reading && (h.v.error || (pane && h.v.loaded && (!this.shell(id) || !hasReplyActivity(h.v)))))) void this.openOn(h);
      return h.v;
    }
    const v = new ThreadView(this.app, id);
    const held = { v, n: 1, generation: 0, reading: false };
    this.held.set(id, held);
    void this.openOn(held);
    return v;
  }
  release(id: string) {
    const h = this.held.get(id);
    if (!h || --h.n > 0) return;
    this.held.delete(id);
    h.v.closed = true;
    void this.app.engine.threadClose({ id }).catch(() => {});
  }
  retry(id: string) {
    const h = this.held.get(id);
    if (h && !h.reading) void this.openOn(h);
  }
  private async openOn(h: Held) {
    const { v } = h;
    if (v.closed) return;
    const generation = ++h.generation;
    const previousGap = h.missing;
    h.reading = true;
    v.error = false;
    try {
      const draftVersion = v.composer.version;
      const paging = this.app.has('paging');
      if (paging) v.pageSize = THREAD_TAIL;
      const d = await this.app.engine.threadOpen({ id: v.id, ...(paging ? { limit: THREAD_TAIL, compact: true } : {}) });
      if (v.closed || generation !== h.generation) return;
      if (!d.shell.sideOf || d.shell.id !== v.id) throw new Error('Unexpected side thread');
      if (v.loaded) v.refresh(d, draftVersion);
      else v.load(d, draftVersion);
      this.put(d.shell);
      if (h.missing && d.entries.some(e => e.id === h.missing)) h.missing = undefined;
      // A delta arrived during the initial read. Recover once per missing reply.
      if (h.missing && h.missing !== previousGap) void this.openOn(h);
    } catch {
      if (!v.closed && generation === h.generation) v.error = true;
    } finally {
      if (generation === h.generation) h.reading = false;
    }
  }
  private again() {
    for (const h of this.held.values()) void this.openOn(h);
    const owners = [...this.asked];
    this.asked.clear();
    for (const o of owners) this.load(o);
  }
}

const all = new WeakMap<App, Sides>();
export function sidesOf(app: App): Sides {
  let s = all.get(app);
  if (!s) all.set(app, (s = new Sides(app)));
  return s;
}

// ---------- what the person does ----------

/** Opens the thread's side chat beside it (made the first time), or a new one with `fresh`. */
export async function openSideChat(app: App, owner: string, fresh = false) {
  try {
    const r = await app.engine.call('side.open', { threadId: owner, fresh });
    sidesOf(app).put(r.side);
    sidePane.owner = owner;
    sidePane.side = r.side.id;
    return r.side;
  } catch (e) {
    app.fail(e);
    return null;
  }
}

/** Shows a side thread (a second opinion, read in full) where the side chat shows. */
export function showSide(owner: string, sideId: string) {
  sidePane.owner = owner;
  sidePane.side = sideId;
}

export function closeSide() {
  sidePane.owner = sidePane.side = null;
}

/** The agent a second opinion asks by default, as the engine picks it: the first of the others ready, in the existing
 *  Lumen's order; the thread's own agent when none is. */
const ORDER: Record<string, string[]> = {
  claude: ['codex', 'antigravity', 'cursor', 'opencode', 'muse'],
  codex: ['claude', 'antigravity', 'cursor', 'opencode', 'muse'],
  antigravity: ['claude', 'codex', 'cursor', 'opencode', 'muse'],
};
export function opinionAgents(app: App, own: string | undefined, machineId?: string): P.Agent[] {
  // Round 22: only the agents the thread's computer has.
  const ready = offeredOn(app, machineId).filter((a) => !a.bot && !a.problem && a.id !== own);
  const order = ORDER[own ?? ''] ?? ['claude', 'codex', 'antigravity', 'cursor', 'opencode', 'muse'];
  return [...ready].sort((a, b) => rank(order, a.id) - rank(order, b.id));
}
const rank = (order: string[], id: string) => (order.includes(id) ? order.indexOf(id) : order.length);

/** Another agent reads a reply and says what it thinks; its card comes under the reply. */
export async function askOpinion(app: App, owner: string, entryId?: string, agentId?: string) {
  try {
    const r = await app.engine.call('side.opinion', { threadId: owner, ...(entryId ? { entryId } : {}), ...(agentId ? { agentId } : {}) });
    sidesOf(app).put(r.side);
    return r.side;
  } catch (e) {
    app.fail(e);
    return null;
  }
}

export async function removeSide(app: App, id: string) {
  try {
    await app.engine.call('side.remove', { id });
  } catch (e) {
    app.fail(e);
  }
}

/** The person's own words as a quote, for the thread's message box. */
export function quoted(text: string) {
  return text
    .trim()
    .split('\n')
    .map((l) => (l ? `> ${l}` : '>'))
    .join('\n');
}

/** Use in thread: the answer as a quote in the thread's message box (on this screen), or in its kept draft. */
export async function useInThread(app: App, owner: string, text: string) {
  const quote = quoted(text) + '\n\n';
  const ta = document.querySelector<HTMLTextAreaElement>(`[data-thread-box="${CSS.escape(owner)}"] textarea, .cwrap textarea, .pcomp textarea`);
  if (ta && app.detail?.id === owner) {
    const had = ta.value.trimEnd();
    ta.value = had ? `${had}\n\n${quote}` : quote;
    ta.dispatchEvent(new Event('input', { bubbles: true }));
    ta.focus();
    ta.setSelectionRange(ta.value.length, ta.value.length);
    if (app.layout !== 'computer') closeSide();
    return app.say(WSD.usedInThread);
  }
  // Not on this screen (a side chat in a window of its own): into the thread's kept draft, and to the main window,
  // which puts it in the box if the thread shows there.
  try {
    const d = await app.engine.threadOpen({ id: owner });
    const had = (d.draft ?? '').trimEnd();
    await app.engine.threadUpdate({ id: owner, draft: had ? `${had}\n\n${quote}` : quote });
    if (inTauri()) {
      const { emitTo } = await import('@tauri-apps/api/event');
      await emitTo('main', 'lumen-side-use', { threadId: owner, text: quote }).catch(() => {});
    }
    app.say(WSD.usedInThread);
  } catch (e) {
    app.fail(e);
  }
}

export async function copyText(app: App, text: string) {
  try {
    await navigator.clipboard.writeText(text);
    app.say(WSD.copied);
  } catch {
    app.warn(WSD.copyFailed);
  }
}

/** PLATFORM-24: text out through the system's share sheet where this device has one (a phone's, a Mac's or a PC's
 *  web view that offers it; Android's own through the app), otherwise copied. */
export async function shareText(app: App, title: string, text: string) {
  const android = (window as unknown as { LumenAndroid?: { shareText?: (t: string, x: string) => void } }).LumenAndroid;
  if (android?.shareText) return void android.shareText(title, text.slice(0, 200_000));
  const nav = navigator as Navigator & { share?: (d: { title?: string; text?: string }) => Promise<void> };
  if (typeof nav.share === 'function') {
    try {
      await nav.share({ title, text });
      return;
    } catch (e) {
      if ((e as { name?: string }).name === 'AbortError') return;
    }
  }
  try {
    await navigator.clipboard.writeText(text);
    app.say(WSD.shareNone);
  } catch {
    app.warn(WSD.copyFailed);
  }
}

/** The whole thread as Markdown (secrets hidden by the engine) to the share sheet. */
export async function shareThread(app: App, id: string) {
  try {
    const r = await app.engine.call('thread.export', { id });
    await shareText(app, app.shells.get(id)?.title || r.filename, r.markdown);
  } catch (e) {
    app.fail(e);
  }
}

/** Threads shared as a gist in this run of the app: the next share updates it without asking. */
export const gisted = new Set<string>();
export async function shareGist(app: App, id: string) {
  try {
    const r = await app.engine.call('thread.gist', { id });
    gisted.add(id);
    try {
      await navigator.clipboard.writeText(r.url);
    } catch {
      /* the link is in the toast's words too */
    }
    app.say(r.updated ? WSD.gistUpdated : WSD.gistDone);
    return r;
  } catch (e) {
    // The engine says why in words written for her (gh missing or signed out, GitHub's refusal): those, not a
    // general "unavailable".
    const m = e instanceof EngineError && e.code === 'unavailable' ? e.message.trim() : '';
    if (m) app.warn(m + (/[.!?)]$/.test(m) ? '' : '.'));
    else app.fail(e);
    return null;
  }
}

// ---------- windows of their own (THREAD-47, SHELL-10, PANELS-51, PLATFORM-09) ----------

/** Whether this app can open windows of its own: the computer's app, or a browser (the checkers). */
export const canOwnWindow = (app: App) => app.layout === 'computer' && !app.client;

/** How long the shell may take to make a window of its own. */
const WINDOW_WAIT = 10_000;

/** A thread or a side chat (round 16: or a GitHub link's page) in a window of its own. In the app the shell makes it;
 *  in a browser, a new tab. */
export async function openOwnWindow(app: App, kind: 'thread' | 'side' | 'gh', id: string, title: string) {
  if (inTauri()) {
    // Round 13: the shell has ten seconds to make it; past that, or when it cannot, she is told, and nothing here
    // waits on it (in build 2 the shell's making of it froze the main window for good on Windows: Sam's 20).
    let timer: ReturnType<typeof setTimeout> | undefined;
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const late = new Promise<never>((_, no) => (timer = setTimeout(() => no(new Error('late')), WINDOW_WAIT)));
      await Promise.race([invoke('window_open', { kind, id, title }), late]);
      if (kind === 'side' && sidePane.owner === id) closeSide();
    } catch {
      app.warn(WSD.windowFailed);
    } finally {
      clearTimeout(timer);
    }
    return;
  }
  const u = new URL(location.href);
  u.searchParams.set('window', kind);
  u.searchParams.set('id', id);
  window.open(u.toString(), '_blank', kind === 'side' ? 'popup,width=440,height=680' : 'popup,width=780,height=820');
}

/** Share as a secret gist: asks the first time in this run of the app (SideSlot draws the question on a computer,
 *  SidePage on a phone, from `sidePane.gist`); again, it updates the same gist. */
export function askGist(app: App, id: string) {
  if (gisted.has(id)) return void shareGist(app, id);
  sidePane.gist = id;
}

/** Side by Side: adds the thread (four at most) and shows them. */
export async function toSplit(app: App, id: string) {
  const { split, MOST } = await import('./split.svelte');
  if (split.ids.includes(id)) return;
  if (split.ids.length >= MOST) return app.warn(WSD.sbsFull);
  split.ids = [...split.ids, id];
}
