import { confirmResult } from '../screens/thread/confirmation';
// What round 2 (PROTOCOL-2.md) does with the app's state: loaded with the screens that use it, so a computer's
// first script does not carry it. Every function takes the app; the engine is reached through engine.call.
import { cue } from '../notify/sounds.svelte';
import { SvelteMap } from 'svelte/reactivity';
import type * as P from '../protocol/types';
import { EngineError } from '../protocol/types';
import type { App } from './app.svelte';
import { W } from '../words';
import { getShell } from '../shell/index';
import { WW } from '../words-work';
import { WS27 } from '../words-r27-steer';

export type GitResult = { ok: true } | { ok: false; text: string; code: string };
const errText = (e: unknown) => (e instanceof EngineError ? e.message : String(e));
const errCode = (e: unknown) => (e instanceof EngineError ? e.code : 'internal');

/** What round 2 keeps beside the app, made once per app. */
export class Work {
  /** Files being attached in a composer, by composer key (a thread's id, or "new"). */
  readonly drafts = new SvelteMap<string, Draft[]>();
  /** Pictures read back for showing, by attachment id: object URLs, the newest few kept. */
  private pics = new Map<string, Promise<string>>();
  /** The message whose keys show on a touch screen (tapped), and the one a search found. */
  msgSel = $state<string | null>(null);
  found = $state<string | null>(null);
  /** A picture opened large. */
  viewing = $state.raw<P.Attachment | null>(null);
  /** A git dialog asked for from a menu, which closes as it is chosen: drawn by the top bar, outside the menu. */
  ask = $state.raw<{ id: string; what: 'isolate' | 'merge' | 'discard' | 'commit' | 'push' | 'pr' | 'undo' | 'memory' } | null>(null);
  constructor(readonly app: App) {}

  picture(a: P.Attachment): Promise<string> {
    let p = this.pics.get(a.id);
    if (!p) {
      p = readPicture(this.app, a);
      this.pics.set(a.id, p);
      // Kept small: a picture's bytes are in memory only while it is one of the last 24 asked for.
      if (this.pics.size > 24) {
        const [k, old] = this.pics.entries().next().value!;
        this.pics.delete(k);
        void old.then((u) => URL.revokeObjectURL(u), () => {});
      }
    }
    return p;
  }
}
const works = new WeakMap<App, Work>();
export function work(app: App) {
  let w = works.get(app);
  if (!w) works.set(app, (w = new Work(app)));
  return w;
}

// ---------- pin, export, search, prompts, files ----------
export async function togglePin(app: App, id: string) {
  const s = app.shells.get(id);
  if (!s) return;
  const pinned = !s.pinned;
  try {
    await app.engine.threadUpdate({ id, pinned });
    app.say(pinned ? WW.pinnedToast : WW.unpinnedToast);
  } catch (e) {
    app.fail(e);
  }
}
export async function exportThread(app: App, id: string, how: 'save' | 'copy') {
  try {
    const r = await app.engine.call('thread.export', { id });
    if (how === 'copy') {
      try {
        void navigator.clipboard?.writeText(r.markdown).catch(() => {});
      } catch {
        /* no clipboard */
      }
      return app.say(WW.copiedMd);
    }
    // The shell's way: the system's save dialog in the app, Android's own on a phone, a download in a browser.
    if (await (await getShell()).saveFile(r.filename, r.markdown, 'text/markdown')) app.say(WW.saved(r.filename));
  } catch (e) {
    app.fail(e);
  }
}
/** Lumen's own slash commands (PROTOCOL-2.md): each runs its method, through the same dialog as its menu item where
 *  that asks first. Returns false for a name that is not one of them. */
export function lumenCommand(app: App, id: string, name: string): boolean {
  const wk = work(app);
  switch (name) {
    case 'fork':
      void fork(app, id);
      return true;
    case 'export':
      void exportThread(app, id, 'save');
      return true;
    case 'retry':
      void app.engine.threadRetry({ id }).then(
        () => app.say(W.retrying),
        (e) => app.fail(e),
      );
      return true;
    case 'undo':
      wk.ask = { id, what: 'undo' };
      return true;
    case 'worktree':
      wk.ask = { id, what: 'isolate' };
      return true;
    case 'merge':
    case 'discard':
    case 'commit':
      wk.ask = { id, what: name };
      return true;
    case 'pr':
      wk.ask = { id, what: 'pr' };
      return true;
    default:
      return false;
  }
}
export async function search(app: App, query: string, limit = 20): Promise<P.SearchHit[]> {
  if (!query.trim()) return [];
  // REMOTE.md (round 9): while the phone is away, its search reads the offline copy.
  const kept = app.away?.search(query, limit);
  if (kept) return kept;
  if (!app.has('search')) return [];
  try {
    return (await app.engine.call('search', { query, limit })).hits;
  } catch {
    return [];
  }
}
/** Opens a thread a search found, and the entry it found when there is one. */
export function openHit(app: App, h: P.SearchHit) {
  const w = work(app);
  w.found = h.entryId ?? null;
  if (app.phone) {
    app.pstack = [];
    app.pushPage(h.threadId, 'thread');
  } else app.select(h.threadId, 'thread');
}
export async function loadPrompts(app: App) {
  if (!app.has('prompts') || app.prompts) return;
  try {
    app.prompts = (await app.engine.call('prompts.list', {})).prompts;
  } catch {
    app.prompts = [];
  }
}
export async function putPrompt(app: App, p: { id?: string; name: string; text: string; order?: number; favorite?: boolean }) {
  try {
    const r = await app.engine.call('prompts.put', p);
    // The prompts event brings the whole list; until then, this one is in it.
    const rest = (app.prompts ?? []).filter((x) => x.id !== r.prompt.id);
    app.prompts = [...rest, r.prompt].sort((a, b) => Number(!!b.favorite) - Number(!!a.favorite) || a.order - b.order);
    if (p.favorite === undefined) app.say(WW.promptSaved);
    else if (p.favorite !== !!r.prompt.favorite) app.warn('Update the connected engine to save prompt favorites.');
    return r.prompt;
  } catch (e) {
    app.fail(e);
  }
}
export async function removePrompt(app: App, id: string) {
  try {
    await app.engine.call('prompts.remove', { id });
    app.prompts = (app.prompts ?? []).filter((x) => x.id !== id);
    app.say(WW.promptRemoved);
  } catch (e) {
    app.fail(e);
  }
}
export async function movePrompt(app: App, id: string, d: number) {
  const l = [...(app.prompts ?? [])];
  const k = l.findIndex((x) => x.id === id);
  const j = k + d;
  if (k < 0 || j < 0 || j >= l.length) return;
  if (!!l[k].favorite !== !!l[j].favorite) return;
  const a = { ...l[k], order: l[j].order }, b = { ...l[j], order: l[k].order };
  if (a.order === b.order) a.order += d;
  l[k] = b;
  l[j] = a;
  app.prompts = l;
  try {
    await Promise.all([app.engine.call('prompts.put', { id: a.id, name: a.name, text: a.text, order: a.order }), app.engine.call('prompts.put', { id: b.id, name: b.name, text: b.text, order: b.order })]);
  } catch (e) {
    app.fail(e);
  }
}
export async function findFiles(app: App, at: { threadId?: string; projectId?: string }, query: string): Promise<string[]> {
  try {
    return (await app.engine.call('files.search', { ...at, query, limit: 20 })).paths;
  } catch {
    return [];
  }
}

// ---------- checkpoints and undo ----------
export async function undoTo(app: App, id: string, entryId: string) {
  try {
    const r = await app.engine.call('thread.undo', { id, entryId });
    const v = app.detail?.id === id ? app.detail : null;
    if (v) v.restores = [...v.restores.filter((x) => x.id !== r.restore.id), r.restore].slice(-20);
    app.say(WW.undone);
  } catch (e) {
    if (e instanceof EngineError && e.code === 'conflict') app.warn(app.shells.get(id)?.run === 'working' || app.shells.get(id)?.run === 'waiting' ? WW.undoWorking : WW.undoNotGit);
    else app.fail(e);
  }
}
export async function undoRestore(app: App, id: string, restoreId: string) {
  try {
    await app.engine.call('thread.restore.undo', { id, restoreId });
    const v = app.detail?.id === id ? app.detail : null;
    if (v) v.restores = v.restores.map((x) => (x.id === restoreId ? { ...x, undone: true } : x));
    app.say(WW.undoUndone);
  } catch (e) {
    app.fail(e);
  }
}

// ---------- worktrees and git ----------
async function gitCall(fn: () => Promise<unknown>): Promise<GitResult> {
  try {
    await fn();
    return { ok: true };
  } catch (e) {
    return { ok: false, text: errText(e), code: errCode(e) };
  }
}
export async function isolate(app: App, id: string, carry: boolean) {
  const s = app.shells.get(id);
  const working = s?.run === 'working' || s?.run === 'waiting';
  const r = await gitCall(() => app.engine.call('thread.isolate', { id, carry }));
  if (r.ok) app.say(working ? WW.isolateLater : WW.isolated);
  else app.fail(new EngineError(r.code as never, r.text));
  return r;
}
export async function merge(app: App, id: string): Promise<GitResult> {
  try {
    const r = await app.engine.call('thread.merge', { id });
    confirmResult(app, id, 'merge', 'Staged only. No commit. ' + r.summary);
    return { ok: true };
  } catch (e) {
    return { ok: false, text: errText(e), code: errCode(e) };
  }
}
export async function discard(app: App, id: string) {
  const r = await gitCall(() => app.engine.call('thread.discard', { id }));
  if (r.ok) app.say(WW.discarded);
  return r;
}
export async function commit(app: App, id: string, message: string, paths?: string[]): Promise<GitResult & { short?: string }> {
  try {
    const r = await app.engine.call('git.commit', { threadId: id, message, ...(paths ? { paths } : {}) });
    app.say(WW.committed(r.commit.short));
    return { ok: true, short: r.commit.short };
  } catch (e) {
    return { ok: false, text: errText(e), code: errCode(e) };
  }
}
export async function proposeMessage(app: App, id: string) {
  try {
    return (await app.engine.call('git.message', { threadId: id })).message;
  } catch {
    return null;
  }
}
export async function push(app: App, id: string) {
  const branch = app.shells.get(id)?.worktree?.branch ?? app.project(app.shells.get(id)?.projectId)?.branch ?? '';
  const r = await gitCall(() => app.engine.call('git.push', { threadId: id }));
  if (r.ok) app.say(WW.pushed(branch));
  return r;
}
export async function pull(app: App, projectId: string) {
  const r = await gitCall(() => app.engine.call('git.pull', { projectId }));
  if (r.ok) app.say(WW.pulled);
  return r;
}
export async function gitState(app: App, at: { threadId?: string; projectId?: string }) {
  try {
    const g = await app.engine.call('git.state', at);
    if (at.projectId) app.git.set(at.projectId, g);
    return g;
  } catch {
    return null;
  }
}
export async function gitLog(app: App, threadId: string) {
  try {
    return (await app.engine.call('git.log', { threadId, limit: 50 })).commits;
  } catch {
    return [];
  }
}
export async function branches(app: App, projectId: string) {
  try {
    return (await app.engine.call('git.branches', { projectId })).branches;
  } catch {
    return [];
  }
}
export async function openPr(app: App, id: string, p: { title: string; body: string; base?: string; draft?: boolean }): Promise<GitResult> {
  try {
    const r = await app.engine.call('pr.create', { threadId: id, ...p });
    app.say(WW.prOpened(r.pr.number));
    return { ok: true };
  } catch (e) {
    return { ok: false, text: errText(e), code: errCode(e) };
  }
}
export async function refreshPr(app: App, id: string) {
  try {
    await app.engine.call('pr.refresh', { threadId: id });
  } catch (e) {
    app.fail(e);
  }
}
/** A link out: the shell opens http(s) links in the system's browser (BRIDGE.md); a browser opens a tab. */
export { openLink } from './link';

// ---------- forks ----------
function show(app: App, threadId: string) {
  if (app.phone) {
    app.pstack = [];
    app.pushPage(threadId, 'thread');
  } else app.select(threadId, 'thread');
}
function showFork(app: App, original: string, created: string) {
  show(app, created);
  app.say(WW.forked, () => {
    app.toast = null;
    if (app.shells.has(original)) show(app, original);
  });
  if (app.toast) app.toast.act = 'Back to original';
}
export async function fork(app: App, id: string, entryId?: string) {
  try {
    const r = await app.engine.call('thread.fork', { id, ...(entryId ? { entryId } : {}) });
    showFork(app, id, r.threadId);
  } catch (e) {
    app.fail(e);
  }
}
export async function editResend(app: App, id: string, entryId: string, text: string, attachments?: string[]) {
  try {
    // Edit and resend forks the message. Reuse its real files, never IDs in the quote.
    const original = app.detail?.id === id ? app.detail.entries.find(e => e.id === entryId) : undefined;
    if (original?.type === 'user') attachments ??= original.attachments?.map(a => a.id);
    const r = await app.engine.call('thread.editResend', { id, entryId, text, ...(attachments?.length ? { attachments } : {}) });
    showFork(app, id, r.threadId);
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}
export async function retryWith(app: App, id: string, agentId: string) {
  try {
    const r = await app.engine.call('thread.retryWith', { id, agentId });
    showFork(app, id, r.threadId);
  } catch (e) {
    app.fail(e);
  }
}

// ---------- steer, Send Later, the queue ----------
/** Whether a message sent now reaches a working agent after its current step (steer), or waits for the reply's end. */
export function steers(app: App, id: string) {
  const s = app.shells.get(id);
  return app.has('steer') && s?.run === 'working' && (app.has('steer-all') || !!app.agent(s.agentId)?.can?.includes('steer'));
}
/** r27-steer (97): whether the thread's agent itself takes words mid-reply (Claude Code, Codex, OpenCode, Pi); every
 *  other agent is steered too where the engine has `steer-all`, its reply ended quietly and carried on with them. */
export function tellsMidReply(app: App, id: string) {
  const s = app.shells.get(id);
  return !!app.agent(s?.agentId)?.can?.includes('steer');
}
/** r27-steer (97): the toast after a message went to a working agent. */
function steeredWords(app: App, id: string, queued: boolean) {
  const name = app.agentName(app.shells.get(id)?.agentId);
  if (queued) return app.has('steer-all') ? WS27.cantYet(name) : WW.queuedEnd(name);
  return tellsMidReply(app, id) || !app.has('steer-all') ? WW.told(name) : WS27.goesOn(name);
}
export async function steer(app: App, id: string, text: string, attachments?: string[], mentions?: P.Mention[]) {
  const s = app.shells.get(id);
  const name = app.agentName(s?.agentId);
  try {
    // With attachments (r20-mentions: or models and projects named) the message goes as a send: the protocol's steer
    // takes text only. REMOTE.md (round 9): through the outbox; one that waits says so itself.
    let r = attachments?.length || mentions?.length ? await app.out('thread.send', { id, text, ...(attachments?.length ? { attachments } : {}), ...(mentions?.length ? { mentions } : {}) }, id, text) : await app.out('thread.steer', { id, text }, id, text);
    // r27-steer (Sam's 90): with pictures or files (no models or projects named) it was queued; an engine that steers
    // files in takes that queued message now, as its Send now key does. Before, it waited for the reply's end.
    // r27-steer (97): with `steer-all`, one naming models or projects goes now too.
    const filesGo = attachments?.length && !mentions?.length && app.has('steer-files');
    const allGo = (attachments?.length || mentions?.length) && app.has('steer-all');
    if (typeof r !== 'string' && r.queued && (filesGo || allGo)) {
      const q = queuedJustNow(app, id, text);
      if (q) r = await app.out('thread.sendNow', { id, queuedId: q }, id);
    }
    if (typeof r !== 'string') app.say(s?.run === 'working' ? steeredWords(app, id, r.queued) : r.queued ? WW.queuedEnd(name) : W.sendNow(name));
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}
/** r27-steer: the message just queued with these words (the newest such, with files), from the thread on screen. */
export function queuedJustNow(app: App, id: string, text: string): string | undefined {
  const list = app.detail?.id === id ? app.detail.queue : [];
  return [...list].reverse().find((q) => q.text === text && (!!q.attachments?.length || !!q.mentions?.length) && !q.sendAt)?.id;
}
export async function sendLater(app: App, id: string, text: string, at: number, attachments?: string[], mentions?: P.Mention[]) {
  if (at <= Date.now()) {
    app.warn(WW.pastTime);
    return false;
  }
  try {
    const r = await app.out('thread.send', { id, text, at, ...(attachments?.length ? { attachments } : {}), ...(mentions?.length ? { mentions } : {}) }, id, text);
    if (typeof r !== 'string') app.say(WW.scheduled(at));
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}
export async function sendWith(app: App, id: string, text: string, attachments: string[], mentions?: P.Mention[]) {
  const s = app.shells.get(id);
  try {
    const r = await app.out('thread.send', { id, text, attachments, ...(mentions?.length ? { mentions } : {}) }, id, text);
    if (app.chat !== id && typeof r !== 'string' && r.queued) app.say(W.queuedToast(app.agentName(s?.agentId)));
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}
export async function requeue(app: App, id: string, queuedId: string, p: { text?: string; at?: number }) {
  try {
    const r = await app.out('thread.requeue', { id, queuedId, ...p }, id);
    if (p.at && typeof r !== 'string') app.say(WW.scheduled(p.at));
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}
export async function sendNow(app: App, id: string, queuedId: string, stop = false) {
  const s = app.shells.get(id);
  try {
    // r16-opencode: Stop and send, for an agent that cannot be told while it works. An engine before it: Stop, then
    // Send now (the thread is idle by then, so the message starts).
    // r27-steer (97): with `steer-all` nothing is stopped: every agent is steered.
    if (app.has('steer-all')) stop = false;
    if (stop && !app.has('stop-and-send')) await app.out('thread.stop', { id }, id);
    const r = await app.out('thread.sendNow', stop && app.has('stop-and-send') ? { id, queuedId, stop: true } : { id, queuedId }, id);
    if (typeof r !== 'string') app.say(app.has('steer-all') ? steeredWords(app, id, r.queued) : r.queued ? WW.queuedEnd(app.agentName(s?.agentId)) : WW.told(app.agentName(s?.agentId)));
  } catch (e) {
    app.fail(e);
  }
}
/** Send Later's three quick times, from now. */
export function quickTimes(now = Date.now()) {
  const hour = now + 60 * 60_000;
  const eve = new Date(now);
  eve.setHours(18, 0, 0, 0);
  const morning = new Date(now);
  morning.setDate(morning.getDate() + 1);
  morning.setHours(9, 0, 0, 0);
  return [
    { label: WW.inAnHour, at: Math.ceil(hour / 60_000) * 60_000 },
    ...(eve.getTime() > now + 15 * 60_000 ? [{ label: WW.thisEvening, at: eve.getTime() }] : []),
    { label: WW.tomorrowMorning, at: morning.getTime() },
  ];
}

// ---------- attachments ----------
export interface Draft {
  /** Last inline image reference, retained across composer remounts. */
  marker?: string;
  key: string;
  name: string;
  mime: string;
  size: number;
  sent: number;
  attachment?: P.Attachment;
  error?: string;
  /** A small picture for the composer, made from the file itself by the browser (an object URL). */
  thumb?: string;
  /** The small view is the pictures cache's (read back from the engine), not this draft's to let go. */
  cached?: boolean;
  stop?: boolean;
}
const MAX = 20 * 1024 * 1024;
const PIECE = 192 * 1024;
/** Bytes as base64, a piece at a time (never the whole file). */
export function b64(bytes: Uint8Array) {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}
// A batch can finish out of order. Only the first successful attachment makes a sound.
function attachmentCue() {
  let played = false;
  return () => { if (!played) cue('attach'); played = true; };
}
/** Attaches files to a composer: each read and sent in pieces of 192 KB. */
export function attach(app: App, key: string, files: Iterable<File>) {
  const w = work(app);
  const list = w.drafts.get(key) ?? [];
  const ready = attachmentCue();
  for (const f of files) {
    if (list.length >= 10) {
      app.warn(WWords.tooMany);
      break;
    }
    if (f.size > MAX) {
      app.warn(WWords.tooBig(f.name));
      continue;
    }
    const d: Draft = $state({ key: Math.random().toString(36).slice(2), name: f.name || 'pasted', mime: f.type || 'application/octet-stream', size: f.size, sent: 0, ...(f.type.startsWith('image/') ? { thumb: URL.createObjectURL(f) } : {}) });
    list.push(d);
    void upload(app, d, f, ready);
  }
  w.drafts.set(key, [...list]);
}
/** Attaches files on this computer by their paths (the app's picker, or dropped on its window): the engine reads
 *  each itself (attachment.fromPath), so nothing large crosses into the page. A picture's small view is read back
 *  from the engine. */
export function attachPaths(app: App, key: string, paths: Iterable<string>) {
  const w = work(app);
  const list = w.drafts.get(key) ?? [];
  const ready = attachmentCue();
  for (const path of paths) {
    if (list.length >= 10) {
      app.warn(WW.tooMany);
      break;
    }
    const name = path.split(/[\\/]/).pop() || path;
    const d: Draft = $state({ key: Math.random().toString(36).slice(2), name, mime: 'application/octet-stream', size: 0, sent: 0 });
    list.push(d);
    void (async () => {
      try {
        const r = await app.engine.call('attachment.fromPath', { path });
        if (d.stop) return;
        d.attachment = r.attachment;
        ready();
        d.mime = r.attachment.mime;
        d.size = d.sent = r.attachment.size;
        if (r.attachment.kind === 'image') {
          d.cached = true;
          d.thumb = await w.picture(r.attachment);
        }
      } catch (e) {
        const m = String((e as Error)?.message ?? '');
        d.error = /20 MB/.test(m) ? WW.tooBig(name) : /not a file/.test(m) ? WW.notAFile(name) : WW.attachFailed(name);
        app.warn(d.error);
      }
    })();
  }
  w.drafts.set(key, [...list]);
}
const WWords = WW;
async function upload(app: App, d: Draft, f: File, ready: () => void) {
  try {
    const { id } = await app.engine.call('attachment.begin', { name: d.name, mime: d.mime, size: d.size });
    let seq = 0;
    for (let at = 0; at < d.size; at += PIECE) {
      if (d.stop) return;
      const piece = new Uint8Array(await f.slice(at, Math.min(d.size, at + PIECE)).arrayBuffer());
      await app.engine.call('attachment.chunk', { id, seq: seq++, data: b64(piece) });
      d.sent = Math.min(d.size, at + PIECE);
    }
    const r = await app.engine.call('attachment.end', { id });
    if (!d.stop) { d.attachment = r.attachment; ready(); }
  } catch {
    d.error = WW.attachFailed(d.name);
  }
}
export function unattach(app: App, key: string, k: string) {
  const w = work(app);
  const list = w.drafts.get(key) ?? [];
  const d = list.find((x) => x.key === k);
  if (d) {
    d.stop = true;
    if (d.thumb && !d.cached) URL.revokeObjectURL(d.thumb);
  }
  w.drafts.set(
    key,
    list.filter((x) => x.key !== k),
  );
}
export function clearDrafts(app: App, key: string, sent?: readonly string[]) {
  const w = work(app);
  const rest = (w.drafts.get(key) ?? []).filter(d => {
    // A fresh attachment can be added while the previous message is in flight.
    if (sent && (!d.attachment || !sent.includes(d.attachment.id))) return true;
    if (d.thumb && !d.cached) URL.revokeObjectURL(d.thumb);
    return false;
  });
  if (rest.length) w.drafts.set(key, rest);
  else w.drafts.delete(key);
}
/** A picture's bytes read back from the engine in pieces, as an object URL. */
async function readPicture(app: App, a: P.Attachment): Promise<string> {
  const parts: Uint8Array[] = [];
  let from = 0,
    total = Infinity;
  while (from < total) {
    const r = await app.engine.call('attachment.read', { id: a.id, from, limit: PIECE });
    total = r.total;
    if (!r.data) break;
    const bin = atob(r.data);
    const u = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i);
    parts.push(u);
    from += u.length;
  }
  if (!parts.length) throw new Error('no bytes');
  return URL.createObjectURL(new Blob(parts as BlobPart[], { type: a.mime }));
}

// Uploading a file for a question never consumes another message's draft or thumbnail.
export async function questionFile(app: App, f: File | string) {
  if(typeof f==='string')return (await app.engine.call('attachment.fromPath',{path:f})).attachment;
  if(f.size>MAX)throw new Error(WW.tooBig(f.name));
  const d:Draft={key:'question',name:f.name,mime:f.type||'application/octet-stream',size:f.size,sent:0};
  await upload(app,d,f,attachmentCue());
  if(!d.attachment)throw new Error(d.error||WW.attachFailed(f.name));
  return d.attachment;
}
