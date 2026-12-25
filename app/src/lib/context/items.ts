// What Lumen's own right-click menu offers for each kind of thing (POLISH.md 64). It gathers actions the app already
// has (a row's quick actions, a message's bar of keys, the thread's More menu, the list's project menu, Settings'
// Projects) and invents none: each item runs the same function as its key, shows the same key hint, and follows the
// same rules (what does not apply now is absent; what a key greys elsewhere is greyed here too).
import { beginReply, replyTarget } from '../screens/thread/reply-target';
import { replyText } from '../screens/steps/reply-text';
import { offeredOn } from '../state/machine-agents.svelte';
import type { App } from '../state/app.svelte';
import { openGit } from '../screens/git/links';
import { GL } from '../screens/git/words-open';
import type { AgentEntry, UserEntry } from '../protocol/types';
import type { Opening } from './open.svelte';
import { KEY_ICON, W } from '../words';
import { WW } from '../words-work';
import { WM } from '../words-memory';
import { WC } from '../words-thread';
import { WX } from './words';
import { threadLink } from './shortcuts';
import { withMod } from '../platform';
import { snoozeTime } from '../time';
import { fork, openLink, retryWith, togglePin } from '../state/work.svelte';
import { openMemory, rememberText } from '../state/memory.svelte';
import { picMenu } from '../media/registry';
import { WF } from '../words-filing';
import { allTags, archive, canArchive, foldersOf, setFolder, toggleTag, unarchive } from '../filing/actions';
import { canPick, picked, togglePick } from '../state/pick.svelte';
import { WRG } from '../words-review';
import { navFor as reviewNav } from '../review/nav.svelte';
import { promptOf } from '../undo/key.svelte';
import { WUN } from '../words-undo';
import { openGh } from '../screens/git/gh-links.svelte';
import { readGh } from '../screens/git/gh-url';
import { WGL } from '../screens/git/words-ghlinks';
import { pathItems } from '../screens/files/path-open';
import { WPA } from '../screens/files/words-paths';
import { folderMenu, threadEntry } from '../folders/menu';
// Round 18 (lane thread): a message's other keys, so its menu holds every one of them (a finger's only way to them).
import { askOpinion, opinionAgents, shareText } from '../screens/side/side.svelte';
import { WSD } from '../screens/side/words-side';
import { voice } from '../voice/voice.svelte';
import { WV } from '../voice/words-voice';
import { caretAt, selectText } from './select';
// Round 26 (lane projects): a thread with no project made a project; a project moved to another computer.
import { openProjects } from '../projects/open.svelte';
import { WR26P } from '../words-r26-projects';

export type Act = { label: string; icon?: string; agent?: string; keys?: string[]; chord?: string; red?: boolean; disabled?: boolean; tip?: string; run?: () => unknown; sub?: Act[]; away?: boolean };
// away: the item takes the person somewhere else (a thread, Settings, New thread), so the focus is not put back on the item.
export type Entry = Act | 'sep';
/** The dialogs an item asks first with, drawn by the menu's host as the key's own place draws them. */
export type Ask =
  | { k: 'rename'; id: string }
  | { k: 'delete'; id: string }
  | { k: 'prename'; id: string }
  | { k: 'premove'; id: string }
  | { k: 'undo'; id: string; eid: string }
  // Round 9 (lane undo): Undo This Turn, from the person's message that started the turn.
  | { k: 'undoTurn'; id: string; eid: string }
  | { k: 'edit'; id: string; eid: string; text: string }
  | { k: 'note'; id: string; text: string }
  // Round 9: a new tag or folder for a thread, and a project's folder renamed or removed.
  | { k: 'tag'; id: string }
  | { k: 'folder'; id: string }
  | { k: 'frename'; pid: string; name: string }
  | { k: 'fremove'; pid: string; name: string }
  // Round 16 (ghlinks): a program a reply names, run only after this question, which names it.
  | { k: 'run'; tid: string; path: string; name: string };
/** `held`: a finger's sheet for a thread starts with the thread itself and a request's two keys (round 9, p9). */
export type Menu = { title: string; items: Entry[]; held?: string };

const PICTURE = 'img, picture, video, canvas';

/** Waits until the thread `id` is open and loaded (a request's Allow and Deny act on the thread on screen). */
function loaded(app: App, id: string) {
  return new Promise<void>((ok) => {
    const t0 = performance.now();
    const go = () => ((app.detail?.id === id && app.detail.loaded) || app.sel !== id || performance.now() - t0 > 3000 ? ok() : requestAnimationFrame(go));
    go();
  });
}
export async function decide(app: App, id: string, allow: boolean) {
  if (app.sel !== id) app.openRow(id);
  await loaded(app, id);
  if (allow) await app.allow('once');
  else await app.deny();
}

function thread(app: App, id: string, ask: (a: Ask) => void, touch = false): Entry[] {
  const s = app.shells.get(id);
  if (!s) return [];
  // The keys are a computer's (keys.ts): a phone and a Fold have none.
  const k = (...x: string[]) => (app.layout === 'computer' ? x : undefined);
  const shortcut = (letter: string) => {
    if (touch || app.layout !== 'computer') return {};
    const copy = letter === 'C';
    const mod = app.os === 'mac' ? 'Meta' : 'Control';
    const key = copy ? withMod(app.os, letter) : (app.os === 'mac' ? '⌥' : 'Alt ') + letter;
    return { chord: (copy ? mod : 'Alt') + '+' + letter, keys: [key] };
  };
  const out: Entry[] = [];
  // A finger's sheet draws a request's Deny and Allow once as its two big keys instead (ContextHost, round 9).
  if (!touch && !s.done && s.attention.kind === 'request' && !app.answers.has(id)) {
    out.push({ label: W.allowKey('once'), icon: KEY_ICON.allow, keys: k('Ctrl+Shift+A'), run: () => decide(app, id, true) });
    out.push({ label: W.deny, icon: KEY_ICON.deny, keys: k('Ctrl+Shift+D'), run: () => decide(app, id, false) }, 'sep');
  }
  out.push({ label: WX.open, icon: KEY_ICON.open, keys: k('Enter'), run: () => (app.layout === 'computer' ? app.openThread(id) : app.openRow(id)), away: true });
  out.push({ label: `${W.rename}…`, icon: 'square-pen', ...shortcut('R'), run: () => ask({ k: 'rename', id }) });
  if (app.has('tags')) {
    const starred = s.tags?.includes('starred');
    out.push({ label: starred ? 'Unstar thread' : 'Star thread', icon: 'star', ...shortcut('S'), tip: 'Toggle the #starred tag', run: () => toggleTag(app, id, 'starred') });
  }
  const href = threadLink(id);
  if (href) out.push({ label: WX.copyLink, icon: 'link', ...shortcut('C'), run: () => app.copy(href) });
  out.push('sep');
  if (!s.done) out.push({ label: W.markDone, icon: 'circle-check', keys: k('Ctrl+Shift+E'), run: () => app.markDone(id) });
  if (s.snoozedUntil) out.push({ label: W.wake, icon: 'clock', ...shortcut('H'), run: () => app.wake(id) });
  else out.push({ label: W.snoozedUntil(snoozeTime(Date.now()).words).replace(/^Snoozed/, 'Snooze').replace(/\.$/, ''), icon: 'clock', ...shortcut('H'), run: () => app.snooze(id) });
  if (app.has('pin')) out.push({ label: s.pinned ? WW.unpin : WW.pin, icon: 'pin', run: () => togglePin(app, id) });
  // Round 9 (SHELL-01, 05, 07, 08): archive, pick, tags and folder, as the current Lumen's thread menu files them.
  if (app.has('archive')) {
    if (s.archived) out.push({ label: WF.unarchive, icon: 'archive-restore', ...shortcut('E'), run: () => unarchive(app, id) });
    // While its agent works or waits it does not apply, so it is absent (as the menu's other items).
    else if (canArchive(app, id)) out.push({ label: WF.archive, icon: 'archive', ...shortcut('E'), run: () => archive(app, [id]) });
  }
  out.push('sep');
  if (canPick(app) && app.listOrder().includes(id)) out.push({ label: picked.has(id) ? WF.deselect : WF.select, icon: 'list-checks', run: () => togglePick(app, id) });
  if (app.has('tags')) {
    const on = s.tags ?? [];
    const all = [...on, ...allTags(app).filter((t) => !on.includes(t))].slice(0, 8);
    // With no tag anywhere yet, one item asks for the first; with some, a group of them (a menu stays short).
    if (!all.length) out.push({ label: `${WF.addTag}…`, icon: 'hash', run: () => ask({ k: 'tag', id }) });
    else out.push({ label: WF.tags, icon: 'hash', sub: [...all.map((t) => ({ label: '#' + t, icon: on.includes(t) ? 'check' : 'hash', run: () => toggleTag(app, id, t) })), { label: `${WF.newTag}…`, icon: 'plus', run: () => ask({ k: 'tag', id }) }] });
  }
  // Round 28 (lane folders, Sam's 105): her own folders (folders/menu.ts) take the place of a project's folders here.
  if (app.has('thread-folders')) out.push(threadEntry(app, id));
  else if (app.has('folders') && s.projectId) {
    const fs = foldersOf(app, s.projectId);
    const sub: Act[] = fs.map((f) => ({ label: f, icon: s.folder === f ? 'check' : 'folder', run: () => setFolder(app, id, s.folder === f ? '' : f) }));
    sub.push({ label: `${WF.newFolder}…`, icon: 'folder-plus', run: () => ask({ k: 'folder', id }) });
    if (s.folder) sub.push({ label: WF.outOfFolder, icon: 'x', run: () => setFolder(app, id, '') });
    if (sub.length === 1) out.push({ label: `${WF.toNewFolder}…`, icon: 'folder-plus', run: () => ask({ k: 'folder', id }) });
    else out.push({ label: WF.folder, icon: 'folder', sub });
  }
  // Round 26, item 26: its folder made a project, the thread filed in it (projects/MakeProject.svelte).
  if (app.has('project-move') && !s.projectId && !s.sideOf && !app.agents.find((x) => x.id === s.agentId)?.bot) {
    const busy = s.run === 'working' || s.run === 'waiting';
    out.push({ label: WR26P.makeProject, icon: 'folder-plus', disabled: busy, tip: busy ? WR26P.makeWorking : undefined, run: () => openProjects({ kind: 'fromThread', threadId: id }), away: true });
  }
  out.push('sep');
  if (app.has('forks')) out.push({ label: WW.forkThread, icon: 'git-branch', run: () => fork(app, id), away: true });
  if (s.title) out.push({ label: WX.copyTitle, icon: 'copy', run: () => app.copy(s.title) });
  out.push('sep', { label: `${W.delete}…`, icon: 'x', red: true, run: () => ask({ k: 'delete', id }) });
  return out;
}

/** A link's menu. Round 16 (ghlinks): a GitHub link offers Lumen's page and the browser, whichever a click opens. */
function linkItems(app: App, link: HTMLAnchorElement, ask: (a: Ask) => void): Entry[] {
  // A path a reply names (round 16): its own menu.
  if (link.dataset.path) return pathItems(app, link, (r) => ask({ k: 'run', ...r }));
  const href = link.href;
  const gh = app.has('github') ? readGh(href) : null;
  if (gh)
    return [
      { label: WGL.openInLumen, icon: 'git-pull-request', run: () => openGh(app, gh, link) },
      { label: WGL.openInBrowser, icon: 'external-link', run: () => openLink(href) },
      { label: WGL.copyLink, icon: 'link', run: () => app.copy(href) },
    ];
  return [
    { label: WX.openLink, icon: 'external-link', run: () => openLink(href) },
    { label: WX.copyLink, icon: 'link', run: () => app.copy(href) },
  ];
}

function message(app: App, at: Opening, eid: string, ask: (a: Ask) => void): Entry[] | null {
  const t = at.target;
  const link = t.closest<HTMLAnchorElement>('a[href]');
  if (link) return linkItems(app, link, ask);
  // A picture: what it offers itself (round 9, media/registry.ts), or nothing.
  if (t.closest(PICTURE)) return picMenu(t)?.items ?? null;
  const pre = t.closest('pre');
  if (pre && !at.sel) return [{ label: WX.copyCode, icon: 'copy', run: () => app.copy(pre.textContent ?? '') }];
  const v = app.detail;
  const e = v?.entries.find((x) => x.id === eid) as UserEntry | AgentEntry | undefined;
  if (!v || !e || (e.type !== 'user' && e.type !== 'agent')) return null;
  const id = v.id;
  const s = app.shells.get(id);
  const out: Entry[] = [];
  const words = e.type === 'agent' ? replyText(e.text, e.state === 'working') : e.text;
  // Over selected text, Copy copies the selection, with the system's key for it.
  if (at.sel) out.push({ label: WC.copy, icon: 'copy', keys: app.layout === 'computer' ? [withMod(app.os, 'C')] : undefined, run: () => app.copy(at.sel) });
  else if (words) out.push({ label: WC.copy, icon: 'copy', run: () => app.copy(words) });
  // Round 18 (lane thread): a finger held on a message opens this menu, so its words are the system's to select once
  // this is chosen (context/select.ts).
  if (at.touch && e.text) {
    const caret = caretAt(at);
    out.push({ label: WX.selectText, icon: 'align-left', run: () => selectText(at, caret) });
  }
  // A reply still being written has no keys (Conversation.svelte).
  if (e.type === 'agent' && e.state === 'working') return out;
  const working = s?.run === 'working' || s?.run === 'waiting';
  const forks = app.has('forks');
  const keys: Act[] = [];
  if (forks && e.type === 'user') keys.push({ label: WW.editResend, icon: 'pencil', run: () => ask({ k: 'edit', id, eid, text: e.text }) });
  if (forks) keys.push({ label: WW.fork, icon: 'git-fork', run: () => fork(app, id, e.id), away: true });
  if (app.has('memory') && app.project(s?.projectId)) keys.push({ label: WM.remember, icon: 'bookmark', run: () => ask({ k: 'note', id, text: at.sel || rememberText(e, at.el) }) });
  const turn = app.has('undo-turn') ? promptOf(v.entries, e.id) : undefined;
  if (turn) keys.push({ label: WUN.undoTurn, icon: 'undo-2', disabled: working, tip: working ? WUN.working : undefined, run: () => ask({ k: 'undoTurn', id, eid: turn.id }) });
  if (e.type === 'user' && e.checkpoint && app.has('checkpoints'))
    keys.push({ label: WW.undoTo, icon: turn ? 'file' : 'undo-2', disabled: working, tip: working ? WW.undoWorking : undefined, run: () => ask({ k: 'undo', id, eid: e.id }) });
  // Round 22: only the agents the thread's computer has.
  const others = offeredOn(app, s?.machineId).filter((a) => !a.problem);
  if (forks && e.type === 'agent' && e.id === v.lastAgent?.id && others.length)
    keys.push({ label: WW.retryWith, icon: 'refresh-cw', sub: others.map((a) => ({ label: a.name, agent: a.id, run: () => retryWith(app, id, a.id), away: true })) });
  // Round 18 (lane thread): the reply's own keys (SideKeys, ReadKey), as its bar has them.
  if (e.type === 'agent' && e.text.trim()) {
    if (voice.caps?.speak.ok) keys.push({ label: voice.reading === e.id ? WV.stopReading : WV.readAloud, icon: voice.reading === e.id ? 'square' : 'play', run: () => voice.read(e.id, e.text) });
    if (app.has('second-opinion') && !s?.sideOf) {
      const ops = opinionAgents(app, s?.agentId, s?.machineId);
      if (ops.length > 1) keys.push({ label: WSD.secondOpinion, icon: 'users', sub: ops.map((a) => ({ label: a.name, agent: a.id, run: () => askOpinion(app, id, e.id, a.id) })) });
      else keys.push({ label: ops[0] ? WSD.opinionFrom(ops[0].name) : WSD.opinionSame(app.agentName(s?.agentId)), icon: 'users', run: () => askOpinion(app, id, e.id, ops[0]?.id) });
    }
    keys.push({ label: WSD.shareReply, icon: 'share-2', run: () => shareText(app, s?.title || WSD.shareReply, words) });
  }
  if (out.length && keys.length) out.push('sep');
  return [...out, ...keys];
}

function project(app: App, id: string, ask: (a: Ask) => void): Entry[] {
  if (!app.project(id)) return [];
  const out: Entry[] = [];
  // New thread on a phone's app needs the computer's projects; it is the same key as the sidebar's.
  out.push({
    label: WX.newHere,
    icon: 'plus',
    away: true,
    run: () => {
      app.startNew();
      app.pickProject(id);
    },
  });
  out.push({ label: WX.onlyIts, icon: 'list-filter', run: () => app.setFilter({ projectId: id }), away: true });
  // GITHUB.md: its branches, history, pull requests and issues.
  if (app.has('branches') && app.project(id)?.isGit) out.push({ label: GL.repo, icon: 'git-branch', run: () => void openGit(app, id), away: true });
  out.push('sep', { label: `${W.rename}…`, icon: 'square-pen', run: () => ask({ k: 'prename', id }) });
  // Its icon is changed in Settings' Projects (ICONS.md), where the menu takes the person.
  if (app.has('project-icons')) out.push({ label: `${WX.changeIcon}…`, icon: 'file-plus', run: () => app.openSettings('projects'), away: true });
  if (app.has('memory')) out.push({ label: WM.memory, icon: 'files', run: () => openMemory(app, id), away: true });
  // Round 26, item 25: to another computer of hers (projects/MoveSheet.svelte).
  if (app.has('project-move') && app.machines.length > 1 && !app.project(id)?.moved) out.push({ label: WR26P.move, icon: 'send', run: () => openProjects({ kind: 'move', id }), away: true });
  out.push('sep', { label: `${W.removeProject}…`, icon: 'minus', red: true, run: () => ask({ k: 'premove', id }) });
  return out;
}

function file(app: App, path: string): Entry[] {
  const rv = app.review;
  const f = rv?.files.get(path);
  if (!rv || !f) return [];
  // Round 9 (R9-REVIEW.md): Stage, Unstage and Revert where the engine has them.
  const nav = reviewNav(app, rv);
  const working = nav.working;
  return [
    { label: f.open ? WX.fold : WX.open, icon: f.open ? 'chevron-down' : 'chevron-right', run: () => rv.toggle(path) },
    { label: f.file.viewed ? WX.notViewed : WX.viewed, icon: 'check', run: () => rv.viewed(path) },
    ...(nav.canStage
      ? (['sep', f.file.staged === 'all' ? { label: WRG.unstageFile, icon: 'minus', disabled: working, run: () => nav.stage(path, undefined, true) } : { label: WRG.stageFile, icon: 'plus', disabled: working, run: () => nav.stage(path, undefined, false) }, ...(f.file.staged === 'part' ? [{ label: WRG.unstageFile, icon: 'minus', disabled: working, run: () => nav.stage(path, undefined, true) }] : [])] as Entry[])
      : []),
    'sep',
    { label: WX.copyPath, icon: 'copy', run: () => app.copy(path) },
    ...(nav.canRevert ? (['sep', { label: `${WRG.revertFile}…`, icon: 'undo-2', red: true, disabled: working, tip: working ? WRG.revertWorking : undefined, run: () => nav.askRevert(path) }] as Entry[]) : []),
  ];
}

/** A hunk of a review's diff (`d:<index>:<path>`): stage it or take it out, revert it, comment on it. */
function hunk(app: App, index: number, path: string): Entry[] {
  const rv = app.review;
  const f = rv?.files.get(path);
  const nav = rv && reviewNav(app, rv);
  if (!rv || !f || !nav) return [];
  const at = f.lines.findIndex((l, i) => l.kind === 'hunk' && nav.hunk(f, i).index === index);
  if (at < 0) return [];
  const h = nav.hunk(f, at);
  const st = f.staged?.get(at);
  const working = nav.working;
  const first = f.lines.slice(at + 1).find((l) => l.kind !== 'context' && l.kind !== 'hunk');
  const out: Entry[] = [];
  if (nav.canStage && st !== 'part') out.push(st === 'all' ? { label: WRG.unstageHunk, icon: 'minus', disabled: working, run: () => nav.stage(path, h, true) } : { label: WRG.stageHunk, icon: 'plus', disabled: working, run: () => nav.stage(path, h, false) });
  if (first) out.push({ label: W.comment, icon: 'message-square', run: () => (first.kind === 'del' && first.old !== undefined ? rv.write(path, 'old', first.old) : first.new !== undefined && rv.write(path, 'new', first.new)) });
  if (nav.canRevert) out.push('sep', { label: `${WRG.revertHunk}…`, icon: 'undo-2', red: true, disabled: working, tip: working ? WRG.revertWorking : undefined, run: () => nav.askRevert(path, h) });
  return out;
}

/** The menu for what was right-clicked, or null for none. */
export function menuFor(app: App, at: Opening, ask: (a: Ask) => void): Menu | null {
  const [kind, ...rest] = at.cx.split(':');
  const ref = rest.join(':');
  let title = '';
  let items: Entry[] | null = null;
  if (kind === 't') {
    title = app.shells.get(ref)?.title || W.untitled;
    items = thread(app, ref, ask, at.touch);
  } else if (kind === 'm') {
    title = at.target.closest('a[data-path]') ? WPA.path : at.target.closest('a[href]') ? WX.link : (picMenu(at.target)?.title ?? (at.target.closest('pre') && !at.sel ? WX.code : WX.message));
    const helper = at.target.closest('[data-helper-result]');
    items = helper && !at.sel && !at.target.closest('a, pre, img') ? [] : message(app, at, ref, ask);
    const thread = app.detail?.id;
    const quote = replyTarget(app, at.target, at.sel);
    if (quote && thread && !at.target.closest('a[href]:not([data-path])')) {
      const reply: Act = { label: at.sel ? 'Reply to selection' : 'Reply', icon: 'message-square', away: true, run: () => beginReply(app, thread, quote) };
      items = [reply, ...(items ?? [])];
    }
  } else if (kind === 'gh') {
    // Round 16 (ghlinks): a GitHub link's page in Lumen (GhView.svelte): its links, and words picked there.
    const link = at.target.closest<HTMLAnchorElement>('a[href]');
    title = link ? WX.link : WGL.github;
    items = link ? linkItems(app, link, ask) : at.sel ? [{ label: WC.copy, icon: 'copy', run: () => app.copy(at.sel) }] : null;
  } else if (kind === 'p') {
    title = app.project(ref)?.name ?? WX.project;
    items = project(app, ref, ask);
  } else if (kind === 'h') {
    title = app.machine(ref)?.name ?? WX.machine;
    items = app.machine(ref) ? [{ label: WX.onlyIts, icon: 'list-filter', run: () => app.setFilter({ machineId: ref }), away: true }] : [];
  } else if (kind === 'f') {
    title = ref;
    items = file(app, ref);
  } else if (kind === 'g') {
    // Round 9: a project's folder in the Threads list: `g:<project>:<name>` (lane fix: it was `d:`, which a review's
    // hunk had taken too, so a hunk's ⋯ opened the folder's menu).
    const [pid, ...nm] = rest;
    const name = nm.join(':');
    title = name;
    items = pid && app.has('folders')
      ? [
          { label: `${WF.renameFolder}…`, icon: 'square-pen', run: () => ask({ k: 'frename', pid, name }) },
          'sep',
          { label: `${WF.removeFolder}…`, icon: 'x', red: true, run: () => ask({ k: 'fremove', pid, name }) },
        ]
      : [];
  } else if (kind === 'fd') {
    // Round 28 (lane folders): one of her folders in the Inbox or Threads.
    ({ title, items } = folderMenu(app, ref));
  } else if (kind === 'd') {
    const path = rest.slice(1).join(':');
    title = path;
    items = hunk(app, Number(rest[0]), path);
  }
  // No separator leads, ends or doubles.
  const clean = (items ?? []).filter((x, i, a) => x !== 'sep' || (i > 0 && i < a.length - 1 && a[i + 1] !== 'sep'));
  return clean.length ? { title: WX.menu(title), items: clean, ...(kind === 't' && at.touch ? { held: ref } : {}) } : null;
}
