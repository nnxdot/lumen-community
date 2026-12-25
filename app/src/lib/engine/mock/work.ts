// Round 2 of the MockEngine (PROTOCOL-2.md): forks, steer and Send Later, attachments, files for "@", saved prompts,
// search, checkpoints and undo, worktrees, commits, pushes and pull requests, export. Loaded the first time one of
// these methods is called, so the browser's first script does not carry it. It works on the MockEngine's own state
// through the small interface below; nothing here touches a network or a disk.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { MockEngine } from './MockEngine';
import { generic, ROUND2 } from './MockEngine';
import { uid, type MockThread, type ReviewFileSpec, type World, type Act } from './world';
import { lineCount } from './diff';

/** r26-helpers (C6): what starts a turn: her message, or a wake turn's `helpers-told` notice. */
const startsTurn = (e: P.Entry): e is P.UserEntry | P.NoticeEntry => e.type === 'user' || (e.type === 'notice' && e.notice === 'helpers-told');

/** What this module reaches inside the MockEngine. */
interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  opts: { still: boolean; speed: number; client: boolean; features: string[] };
  runs: Map<string, unknown>;
  afterRun?: (t: MockThread) => void;
  now(): number;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  later(fn: () => void, ms: number): unknown;
  thread(id: string): MockThread;
  touch(t: MockThread, work?: boolean): void;
  entry(t: MockThread, e: P.Entry): void;
  notice(t: MockThread, n: P.NoticeKind, extra?: Partial<P.NoticeEntry>): void;
  create(q: P.Params<'thread.create'>): { threadId: string };
  send(t: MockThread, text: string): { queued: boolean };
  start(t: MockThread, acts: Act[], fresh: boolean): void;
  stop(t: MockThread): void;
  queueChanged(t: MockThread): void;
}

interface Upload {
  name: string;
  mime: string;
  size: number;
  got: number;
  seq: number;
  /** What is kept: the bytes of a picture (to show it), nothing of a file. */
  data: string[];
  done?: P.Attachment;
}
interface Work {
  prompts: P.SavedPrompt[];
  git: Map<string, P.GitState>;
  uploads: Map<string, Upload>;
  pushed: Set<string>;
  prs: number;
}

const MB = 1024 * 1024;
const MAX_FILE = 20 * MB,
  MAX_CHUNK = 256 * 1024,
  MAX_ATTACH = 10;
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));
const has = (m: Inside, f: string) => m.opts.features.includes(f);
const need = (m: Inside, f: string) => {
  if (!has(m, f)) throw new EngineError('bad-request', `no ${f}`);
};

function state(m: Inside): Work {
  if (m.w.work) return m.w.work as Work;
  const big = m.w.threads.length > 200;
  const prompts: P.SavedPrompt[] = big
    ? Array.from({ length: 30 }, (_, i) => ({ id: `sp-${i}`, name: `Saved prompt ${i + 1}`, text: `The text of saved prompt ${i + 1}.`, order: i }))
    : [
        { id: 'sp-review', name: 'Review my changes', text: 'Read the diff of this thread and tell me what could break, file by file.', order: 1 },
        { id: 'sp-tests', name: 'Write the tests', text: 'Write tests for what you just changed. Use the fake agent, never a real service.', order: 2 },
        { id: 'sp-plain', name: 'Say it plainly', text: 'Explain what you did in plain words, in three sentences at most.', order: 3 },
      ];
  const git = new Map<string, P.GitState>();
  m.w.projects.forEach((p, i) => {
    const gh: P.GitState['gh'] = i === 1 ? 'signed-out' : i === 2 ? 'missing' : 'ready';
    git.set(p.id, {
      isGit: p.isGit,
      ...(p.branch ? { branch: p.branch, upstream: `origin/${p.branch}` } : {}),
      ahead: i === 0 ? 2 : 0,
      behind: i === 0 ? 1 : 0,
      dirty: i === 0,
      remote: `git@github.com:example/${p.name}.git`,
      host: i === 2 ? 'other' : 'github',
      gh,
    });
  });
  const w: Work = { prompts, git, uploads: new Map(), pushed: new Set(), prs: 412 };
  m.w.work = w;
  // A thread moved to a worktree while it worked moves when its run ends.
  m.afterRun = (t) => {
    if (t.isolate) {
      const q = t.isolate;
      delete t.isolate;
      isolate(m, t, q.base, q.carry);
    }
  };
  return w;
}

/** Called by the MockEngine for each of round 2's methods. */
export async function handle(eng: MockEngine, method: P.Method, p: Record<string, unknown>): Promise<unknown> {
  const m = eng as unknown as Inside;
  const st = state(m);
  switch (method) {
    case 'thread.steer': {
      need(m, 'steer');
      return steer(m, m.thread(p.id as string), p.text as string);
    }
    case 'thread.requeue': {
      need(m, 'send-later');
      const t = m.thread(p.id as string);
      const q = t.queue.find((x) => x.id === p.queuedId);
      if (!q) throw new EngineError('not-found', String(p.queuedId));
      if (typeof p.text === 'string') {
        if (!p.text.trim()) throw new EngineError('bad-request', 'text');
        q.text = p.text.trim();
      }
      if (p.at !== undefined) {
        if (p.at === 0) delete q.sendAt;
        else q.sendAt = p.at as number;
        if (q.sendAt && q.sendAt > m.now()) wakeAt(m, t, q.sendAt);
        else idleSend(m, t);
      }
      // Round 9: its place in the queue (0 goes next; past the end is the end).
      if (typeof p.to === 'number') {
        t.queue.splice(t.queue.indexOf(q), 1);
        t.queue.splice(Math.max(0, Math.min(p.to, t.queue.length)), 0, q);
      }
      m.queueChanged(t);
      return {};
    }
    case 'thread.sendNow': {
      need(m, 'steer');
      const t = m.thread(p.id as string);
      const k = t.queue.findIndex((x) => x.id === p.queuedId);
      if (k < 0) throw new EngineError('not-found', String(p.queuedId));
      const [q] = t.queue.splice(k, 1);
      m.queueChanged(t);
      // r16-opencode: Stop and send, for an agent that cannot be told while it works.
      const ag = m.w.agents.find((a) => a.id === t.shell.agentId);
      if (p.stop && busy(t) && !ag?.can?.includes('steer')) {
        m.stop(t);
        const go = (n: number) => (busy(t) && n > 0 ? m.later(() => go(n - 1), 50) : m.send(t, q.text));
        go(40);
        return { queued: false };
      }
      return steer(m, t, q.text, q.attachments, q.mentions);
    }
    case 'thread.fork': {
      need(m, 'forks');
      const t = m.thread(p.id as string);
      const k = p.entryId ? t.entries.findIndex((e) => e.id === p.entryId) : t.entries.length - 1;
      if (k < 0) throw new EngineError('not-found', String(p.entryId));
      return { threadId: fork(m, t, k + 1, p.entryId as string | undefined).shell.id };
    }
    case 'thread.editResend': {
      need(m, 'forks');
      const t = m.thread(p.id as string);
      const k = t.entries.findIndex((e) => e.id === p.entryId);
      if (k < 0 || t.entries[k].type !== 'user') throw new EngineError('not-found', String(p.entryId));
      const text = String(p.text ?? '').trim();
      if (!text) throw new EngineError('bad-request', 'text');
      const f = fork(m, t, k, p.entryId as string);
      const atts = attachments(m, st, p.attachments as string[] | undefined);
      m.entry(f, { type: 'user', id: uid('u'), at: m.now(), text, ...(atts ? { attachments: atts } : {}) });
      m.start(f, generic(text, project(m, f)?.name), true);
      return { threadId: f.shell.id };
    }
    case 'thread.retryWith': {
      need(m, 'forks');
      const t = m.thread(p.id as string);
      const ag = m.w.agents.find((a) => a.id === p.agentId);
      if (!ag) throw new EngineError('bad-request', String(p.agentId));
      if (!ag.installed || ag.problem) throw new EngineError('unavailable', ag.id);
      let k = -1;
      for (let i = t.entries.length - 1; i >= 0; i--) if (t.entries[i].type === 'user') {
        k = i;
        break;
      }
      if (k < 0) throw new EngineError('conflict', 'no message');
      const f = fork(m, t, k + 1, t.entries[k].id);
      f.shell.agentId = ag.id;
      delete f.shell.model;
      delete f.shell.effort;
      if (p.model) f.shell.model = p.model as string;
      else if (ag.defaultModel) f.shell.model = ag.defaultModel;
      if (p.effort) f.shell.effort = p.effort as string;
      m.notice(f, 'agent-changed', { agentId: ag.id });
      m.start(f, generic((t.entries[k] as P.UserEntry).text, project(m, f)?.name), true);
      return { threadId: f.shell.id };
    }
    case 'thread.export': {
      need(m, 'export');
      return exportOf(m, m.thread(p.id as string));
    }
    case 'attachment.begin': {
      need(m, 'attachments');
      const size = p.size as number;
      if (size > MAX_FILE) throw new EngineError('bad-request', 'too big');
      if (size < 0) throw new EngineError('bad-request', 'size');
      const id = uid('at');
      st.uploads.set(id, { name: String(p.name), mime: String(p.mime) || 'application/octet-stream', size, got: 0, seq: 0, data: [] });
      return { id };
    }
    case 'attachment.chunk': {
      const u = st.uploads.get(p.id as string);
      if (!u || u.done) throw new EngineError('not-found', String(p.id));
      if (p.seq !== u.seq) throw new EngineError('bad-request', 'seq');
      const data = String(p.data);
      const bytes = Math.floor((data.length * 3) / 4) - (data.endsWith('==') ? 2 : data.endsWith('=') ? 1 : 0);
      if (bytes > MAX_CHUNK) throw new EngineError('bad-request', 'chunk');
      u.got += bytes;
      u.seq++;
      if (u.got > u.size) throw new EngineError('bad-request', 'more than its size');
      if (u.mime.startsWith('image/') && u.size <= 8 * MB) u.data.push(data);
      return {};
    }
    case 'attachment.end': {
      const u = st.uploads.get(p.id as string);
      if (!u) throw new EngineError('not-found', String(p.id));
      if (u.got !== u.size) throw new EngineError('bad-request', 'incomplete');
      u.done ??= { id: p.id as string, name: u.name, mime: u.mime, size: u.size, kind: u.mime.startsWith('image/') ? 'image' : 'file' };
      return { attachment: u.done };
    }
    case 'attachment.fromPath': {
      need(m, 'attachments');
      if (m.opts.client) throw new EngineError('unauthorized', 'local only');
      const path = String(p.path).trim();
      if (!path) throw new EngineError('bad-request', 'path');
      const name = path.split(/[\\/]/).pop() || path;
      const image = /\.(png|jpe?g|gif|webp)$/i.test(name);
      const id = uid('at');
      const a: P.Attachment = { id, name, mime: image ? 'image/png' : 'text/plain', size: 4096, kind: image ? 'image' : 'file' };
      st.uploads.set(id, { name, mime: a.mime, size: a.size, got: a.size, seq: 0, data: [], done: a });
      return { attachment: a };
    }
    case 'attachment.read': {
      const u = st.uploads.get(p.id as string);
      if (!u?.done) throw new EngineError('not-found', String(p.id));
      // What was kept, read back in pieces. A file's bytes are not kept by the mock: it answers with nothing.
      const all = u.data.join('');
      const from = Math.floor((p.from as number) / 3) * 4;
      const n = Math.ceil(Math.min(p.limit as number, MAX_CHUNK) / 3) * 4;
      return { data: all.slice(from, from + n), total: u.data.length ? u.size : 0 };
    }
    case 'files.search':
      return { paths: findFiles(m, p) };
    case 'prompts.list':
      need(m, 'prompts');
      return { prompts: sorted(st.prompts) };
    case 'prompts.put': {
      need(m, 'prompts');
      const name = String(p.name).trim(),
        text = String(p.text).trim();
      if (!name || !text) throw new EngineError('bad-request', 'name and text');
      let sp = p.id ? st.prompts.find((x) => x.id === p.id) : undefined;
      if (p.id && !sp) throw new EngineError('not-found', String(p.id));
      if (!sp) {
        sp = { id: uid('sp'), name, text, order: (p.order as number | undefined) ?? Math.max(0, ...st.prompts.map((x) => x.order)) + 1 };
        st.prompts.push(sp);
      } else Object.assign(sp, { name, text, ...(p.order !== undefined ? { order: p.order as number } : {}) });
      if (typeof p.favorite === 'boolean') sp.favorite = p.favorite;
      m.emit('prompts', { prompts: sorted(st.prompts) });
      return { prompt: sp };
    }
    case 'prompts.remove': {
      const k = st.prompts.findIndex((x) => x.id === p.id);
      if (k < 0) throw new EngineError('not-found', String(p.id));
      st.prompts.splice(k, 1);
      m.emit('prompts', { prompts: sorted(st.prompts) });
      return {};
    }
    case 'search':
      need(m, 'search');
      return { hits: search(m, String(p.query), p.limit as number) };
    case 'thread.undo':
      need(m, 'checkpoints');
      return undo(m, m.thread(p.id as string), p.entryId as string | undefined);
    case 'thread.undoTurn':
      need(m, 'undo-turn');
      return undoTurn(m, m.thread(p.id as string), p.entryId as string | undefined);
    case 'thread.restore.undo': {
      const t = m.thread(p.id as string);
      const r = t.restores?.find((x) => x.id === p.restoreId);
      if (!r) throw new EngineError('not-found', String(p.restoreId));
      if (r.undone) throw new EngineError('conflict', 'already undone');
      if (busy(t)) throw new EngineError('conflict', 'working');
      const kept = t.cps?.get(r.id);
      if (!kept) throw new EngineError('not-found', 'checkpoint');
      setFiles(m, t, kept);
      r.undone = true;
      m.notice(t, 'restore-undone', { restoreId: r.id, detail: r.checkpoint.slice(0, 12) });
      m.emit('entries.reset', { threadId: t.shell.id });
      return {};
    }
    case 'thread.isolate': {
      need(m, 'worktrees');
      const t = m.thread(p.id as string);
      if (t.shell.worktree) throw new EngineError('conflict', 'already in a worktree');
      if (!project(m, t)?.isGit) throw new EngineError('conflict', 'not a git repository');
      if (busy(t)) t.isolate = { ...(p.base ? { base: p.base as string } : {}), ...(p.carry !== undefined ? { carry: p.carry as boolean } : {}) };
      else isolate(m, t, p.base as string | undefined, p.carry as boolean | undefined);
      return {};
    }
    case 'thread.merge': {
      need(m, 'worktrees');
      const t = m.thread(p.id as string);
      const wt = t.shell.worktree;
      if (!wt) throw new EngineError('conflict', 'no worktree');
      if (busy(t)) throw new EngineError('conflict', 'working');
      if (t.conflict) throw new EngineError('conflict', t.conflict);
      const files = t.files.length,
        add = t.files.reduce((n, f) => n + f.add, 0),
        del = t.files.reduce((n, f) => n + f.del, 0);
      delete t.shell.worktree;
      delete t.shell.ahead;
      t.files = [];
      delete t.shell.change;
      t.shell.attention = { kind: 'finished', at: m.now() };
      m.notice(t, 'merged', { detail: wt.branch });
      const g = st.git.get(t.shell.projectId ?? '');
      if (g && t.shell.projectId) {
        g.dirty = true;
        m.emit('git', { projectId: t.shell.projectId, git: g });
      }
      m.emit('review', { threadId: t.shell.id });
      m.touch(t);
      return { summary: `${files} ${files === 1 ? 'file' : 'files'} changed, ${add} insertions(+), ${del} deletions(-)` };
    }
    case 'thread.discard': {
      need(m, 'worktrees');
      const t = m.thread(p.id as string);
      if (!t.shell.worktree) throw new EngineError('conflict', 'no worktree');
      if (busy(t)) m.stop(t);
      delete t.shell.worktree;
      delete t.shell.ahead;
      delete t.shell.pr;
      t.files = [];
      t.commits = [];
      delete t.shell.change;
      t.shell.attention = { kind: 'finished', at: m.now() };
      m.notice(t, 'discarded');
      m.emit('review', { threadId: t.shell.id });
      m.touch(t);
      return {};
    }
    case 'git.state': {
      need(m, 'git');
      if (p.threadId) return gitOf(m, st, m.thread(p.threadId as string));
      const g = st.git.get(String(p.projectId));
      if (!g) throw new EngineError('not-found', String(p.projectId));
      return g;
    }
    case 'git.branches': {
      need(m, 'git');
      const pr = m.w.projects.find((x) => x.id === p.projectId);
      if (!pr) throw new EngineError('not-found', String(p.projectId));
      const now = m.now();
      const names = [pr.branch ?? 'main', 'main', ...[...m.threads.values()].filter((t) => t.shell.projectId === pr.id && t.shell.worktree).map((t) => t.shell.worktree!.branch)];
      return { branches: [...new Set(names)].map((name, i) => ({ name, current: i === 0, remote: name === 'main' || name === pr.branch, at: now - i * 3_600_000 })) };
    }
    case 'git.log': {
      need(m, 'git');
      const t = m.thread(p.threadId as string);
      const lim = Math.max(1, Math.min(200, p.limit as number));
      if (t.shell.worktree) return { commits: commitsOf(m, t).slice(0, lim) };
      const now = m.now();
      const subjects = ['Monthly limits in the meter', 'The relay keeps its mailbox across restarts', 'Fix the Fold seam on the right page', 'Translations for the usage page', 'Engine 31'];
      return { commits: subjects.slice(0, lim).map((subject, i) => ({ id: `c0ffee${i}`.padEnd(40, '0'), short: `c0ffee${i}`, subject, at: now - (i + 1) * 3_600_000 * 5, author: 'Sam' })) };
    }
    case 'git.message': {
      need(m, 'git');
      const t = m.thread(p.threadId as string);
      if (!t.files.length) throw new EngineError('conflict', 'nothing to commit');
      await new Promise((r) => m.later(() => r(undefined), 600 * m.opts.speed));
      const title = t.shell.title || 'Changes';
      const list = t.files.slice(0, 4).map((f) => `- ${f.path.split('/').pop()}`).join('\n');
      return { message: `${title}\n\n${list}` };
    }
    case 'git.commit': {
      need(m, 'git');
      const t = m.thread(p.threadId as string);
      const msg = String(p.message).trim();
      if (!msg) throw new EngineError('bad-request', 'message');
      if (busy(t)) throw new EngineError('conflict', 'working');
      if (!t.files.length) throw new EngineError('conflict', 'nothing to commit');
      if (t.hook) throw new EngineError('conflict', t.hook);
      if (p.staged && p.paths) throw new EngineError('bad-request', 'staged is not with paths');
      // Commit Staged: what is staged goes; a file staged in part stays with the rest of its change.
      if (p.staged && !t.files.some((f) => f.staged)) throw new EngineError('conflict', 'nothing is staged');
      const paths = p.staged ? t.files.filter((f) => f.staged === 'all').map((f) => f.path) : (p.paths as string[] | undefined);
      if (p.staged)
        for (const f of t.files)
          if (f.staged === 'part') {
            delete f.staged;
            delete f.stagedHunks;
          }
      const short = Math.floor(Math.random() * 0xfffffff).toString(16).padStart(7, '0');
      const c: P.Commit = { id: short.padEnd(40, '0'), short, subject: msg.split('\n')[0], at: m.now(), author: 'Sam' };
      (t.commits ??= commitsOf(m, t)).unshift(c);
      t.files = p.staged || paths?.length ? t.files.filter((f) => !(paths ?? []).includes(f.path)) : [];
      if (t.files.length) t.shell.change = { files: t.files.length, add: t.files.reduce((n, f) => n + f.add, 0), del: t.files.reduce((n, f) => n + f.del, 0) };
      else {
        delete t.shell.change;
        if (t.shell.attention.kind === 'review') t.shell.attention = { kind: 'finished', at: m.now() };
      }
      if (t.shell.worktree) t.shell.ahead = t.commits.length;
      m.notice(t, 'committed', { detail: short });
      m.emit('review', { threadId: t.shell.id });
      m.touch(t);
      gitChanged(m, st, t);
      return { commit: c };
    }
    case 'git.push': {
      need(m, 'git');
      const t = m.thread(p.threadId as string);
      const g = gitOf(m, st, t);
      if (!g.branch) throw new EngineError('conflict', 'detached');
      if (!g.remote) throw new EngineError('conflict', 'no remote');
      st.pushed.add(t.shell.id);
      m.notice(t, 'pushed', { detail: g.branch });
      m.touch(t);
      gitChanged(m, st, t);
      return {};
    }
    case 'git.pull': {
      need(m, 'git');
      const g = st.git.get(String(p.projectId));
      if (!g) throw new EngineError('not-found', String(p.projectId));
      if (g.ahead && g.behind) throw new EngineError('conflict', 'fatal: Not possible to fast-forward, aborting.');
      g.behind = 0;
      m.emit('git', { projectId: String(p.projectId), git: g });
      return {};
    }
    case 'pr.create': {
      need(m, 'pull-requests');
      const t = m.thread(p.threadId as string);
      const g = gitOf(m, st, t);
      if (g.gh !== 'ready') throw new EngineError('unavailable', `gh ${g.gh}`);
      if (t.shell.pr) throw new EngineError('conflict', 'already open');
      if (!String(p.title).trim()) throw new EngineError('bad-request', 'title');
      if (!st.pushed.has(t.shell.id)) {
        st.pushed.add(t.shell.id);
        m.notice(t, 'pushed', { detail: g.branch });
      }
      const number = ++st.prs;
      const pr: P.PullRequest = { number, url: `https://github.com/example/${project(m, t)?.name ?? 'lumen'}/pull/${number}`, state: p.draft ? 'draft' : 'open', checks: 'pending' };
      t.shell.pr = pr;
      m.notice(t, 'pr-opened', { detail: String(number) });
      m.touch(t);
      if (!m.opts.still)
        m.later(() => {
          if (t.shell.pr?.number !== number) return;
          t.shell.pr = { ...t.shell.pr, checks: 'passing' };
          m.touch(t, false);
        }, 4000 * m.opts.speed);
      return { pr };
    }
    case 'pr.refresh': {
      need(m, 'pull-requests');
      const t = m.thread(p.threadId as string);
      if (t.shell.pr) m.touch(t, false);
      return {};
    }
  }
  throw new EngineError('bad-request', method);
}

/** thread.create with a worktree or attachments. */
export async function create(eng: MockEngine, q: P.Params<'thread.create'>) {
  const m = eng as unknown as Inside;
  const st = state(m);
  if (q.worktree) {
    need(m, 'worktrees');
    const pr = m.w.projects.find((x) => x.id === q.projectId);
    if (!pr?.isGit) throw new EngineError('conflict', 'not a git repository');
  }
  const atts = attachments(m, st, q.attachments);
  const { worktree, base, attachments: _a, ...rest } = q;
  void _a;
  const r = m.create(rest);
  const t = m.thread(r.threadId);
  if (atts) {
    const u = t.entries.find((e): e is P.UserEntry => e.type === 'user');
    if (u) {
      u.attachments = atts;
      m.emit('entry', { threadId: t.shell.id, entry: u });
    }
  }
  if (worktree) isolate(m, t, base, false);
  return r;
}

/** thread.send with a time (Send Later) or attachments. */
export async function send(eng: MockEngine, t: MockThread, q: P.Params<'thread.send'>) {
  const m = eng as unknown as Inside;
  const st = state(m);
  const text = q.text.trim();
  if (!text) throw new EngineError('bad-request', 'text');
  const atts = attachments(m, st, q.attachments);
  if (q.at !== undefined) {
    need(m, 'send-later');
    // Queued until then, even when the agent is idle.
    t.queue.push({ id: uid('q'), at: m.now(), sendAt: q.at, text, ...(atts ? { attachments: atts } : {}) });
    m.queueChanged(t);
    if (q.at > m.now()) wakeAt(m, t, q.at);
    else idleSend(m, t);
    return { queued: true };
  }
  if (busy(t)) {
    t.queue.push({ id: uid('q'), at: m.now(), text, ...(atts ? { attachments: atts } : {}) });
    m.queueChanged(t);
    return { queued: true };
  }
  m.entry(t, { type: 'user', id: uid('u'), at: m.now(), text, ...(atts ? { attachments: atts } : {}) });
  if (t.shell.done) t.shell.done = false;
  m.start(t, generic(text, project(m, t)?.name), true);
  return { queued: false };
}

// ---------- helpers ----------
const busy = (t: MockThread) => t.shell.run === 'working' || t.shell.run === 'waiting';
const project = (m: Inside, t: MockThread) => m.w.projects.find((x) => x.id === t.shell.projectId);
const sorted = (l: P.SavedPrompt[]) => [...l].sort((a, b) => Number(!!b.favorite) - Number(!!a.favorite) || a.order - b.order);

function attachments(m: Inside, st: Work, ids: string[] | undefined): P.Attachment[] | undefined {
  if (!ids?.length) return undefined;
  need(m, 'attachments');
  if (ids.length > MAX_ATTACH) throw new EngineError('bad-request', 'too many');
  return ids.map((id) => {
    const a = st.uploads.get(id)?.done;
    if (!a) throw new EngineError('not-found', id);
    return a;
  });
}

function steer(m: Inside, t: MockThread, text: string, atts?: P.Attachment[], mentions?: P.Mention[]) {
  text = text.trim();
  if (!text) throw new EngineError('bad-request', 'text');
  const ag = m.w.agents.find((a) => a.id === t.shell.agentId);
  if (!busy(t)) {
    if (atts) {
      m.entry(t, { type: 'user', id: uid('u'), at: m.now(), text, attachments: atts });
      m.start(t, generic(text, project(m, t)?.name), true);
      return { queued: false };
    }
    return m.send(t, text);
  }
  // Told now while it works and is not waiting on the person; otherwise queued. r27-steer (97): every agent, as the
  // engine (`steer-all`): told mid-reply, or its reply ended quietly and carried on with her words.
  if (t.shell.run === 'working' && (ag?.can?.includes('steer') || ROUND2.includes('steer-all'))) {
    m.entry(t, { type: 'user', id: uid('u'), at: m.now(), text, steered: m.now(), ...(atts ? { attachments: atts } : {}), ...(mentions?.length ? { mentions } : {}) });
    m.touch(t, false);
    return { queued: false };
  }
  t.queue.push({ id: uid('q'), at: m.now(), text, ...(atts ? { attachments: atts } : {}) });
  m.queueChanged(t);
  return { queued: true };
}

/** Send Later: when its time comes, a message waiting for an idle agent goes in. */
function wakeAt(m: Inside, t: MockThread, at: number) {
  if (m.opts.still) return;
  m.later(() => idleSend(m, t), Math.max(0, Math.min(2 ** 31 - 1, at - m.now())));
}
function idleSend(m: Inside, t: MockThread) {
  if (!m.threads.has(t.shell.id) || busy(t)) return;
  const k = t.queue.findIndex((q) => (q.sendAt ?? 0) <= m.now());
  if (k < 0) return;
  const [q] = t.queue.splice(k, 1);
  m.queueChanged(t);
  m.entry(t, { type: 'user', id: uid('u'), at: m.now(), text: q.text, ...(q.attachments ? { attachments: q.attachments } : {}) });
  m.start(t, generic(q.text, project(m, t)?.name), true);
}

/** A new thread with the first n entries, from where it came. */
function fork(m: Inside, t: MockThread, n: number, entryId?: string): MockThread {
  const now = m.now();
  const id = uid('t');
  const ids = new Map<string, string>();
  const entries = clone(t.entries.slice(0, n)).map((e) => {
    const nid = uid(e.type[0]);
    ids.set(e.id, nid);
    return { ...e, id: nid };
  });
  const s = t.shell;
  const f: MockThread = {
    shell: {
      id,
      ...(s.projectId ? { projectId: s.projectId } : {}),
      machineId: s.machineId,
      title: s.title,
      agentId: s.agentId,
      ...(s.model ? { model: s.model } : {}),
      ...(s.effort ? { effort: s.effort } : {}),
      access: s.access,
      ...(s.branch ? { branch: s.branch } : {}),
      createdAt: now,
      updatedAt: now,
      run: 'idle',
      attention: { kind: 'none', at: now },
      unread: false,
      done: false,
      queued: 0,
      pinned: false,
      forkedFrom: { threadId: s.id, ...(entryId ? { entryId } : {}) },
    },
    entries: entries as P.Entry[],
    pending: [],
    queue: [],
    files: [],
    allowed: new Set(),
  };
  for (const e of f.entries) if (e.type === 'agent' && e.state === 'working') e.state = 'stopped';
  m.threads.set(id, f);
  m.touch(f);
  return f;
}

function exportOf(m: Inside, t: MockThread) {
  const name = (id: string) => m.w.agents.find((a) => a.id === id)?.name ?? id;
  const out = [`# ${t.shell.title || 'Untitled thread'}`, ''];
  for (const e of t.entries) {
    if (e.type === 'user') out.push('**You**', '', e.text, '');
    else if (e.type === 'agent') out.push(`**${name(e.agentId)}**`, '', e.text, '');
  }
  const slug = (t.shell.title || 'thread').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 60) || 'thread';
  return { markdown: out.join('\n'), filename: `${slug}.md` };
}

function setFiles(m: Inside, t: MockThread, files: ReviewFileSpec[]) {
  t.files = clone(files);
  if (t.files.length) t.shell.change = { files: t.files.length, add: t.files.reduce((n, f) => n + f.add, 0), del: t.files.reduce((n, f) => n + f.del, 0) };
  else delete t.shell.change;
  m.emit('review', { threadId: t.shell.id });
  m.touch(t, false);
}

function undo(m: Inside, t: MockThread, entryId?: string) {
  if (busy(t)) throw new EngineError('conflict', 'working');
  if (!project(m, t)?.isGit) throw new EngineError('conflict', 'not a git repository');
  let u: P.UserEntry | undefined;
  for (let i = t.entries.length - 1; i >= 0; i--) {
    const e = t.entries[i];
    if (e.type === 'user' && e.checkpoint && (!entryId || e.id === entryId)) {
      u = e;
      break;
    }
  }
  if (!u?.checkpoint) throw new EngineError('not-found', entryId ?? 'checkpoint');
  // A checkpoint the data set names without its files: nothing was changed before that message.
  const before = t.cps?.get(u.checkpoint) ?? [];
  const r: P.Restore = { id: uid('r'), at: m.now(), checkpoint: u.checkpoint, entryId: u.id, undone: false };
  // The files as they are now, so the restore can be undone.
  (t.cps ??= new Map()).set(r.id, clone(t.files));
  setFiles(m, t, before);
  (t.restores ??= []).push(r);
  if (t.restores.length > 20) t.restores.shift();
  m.notice(t, 'restored', { restoreId: r.id, detail: u.checkpoint.slice(0, 12) });
  m.emit('entries.reset', { threadId: t.shell.id });
  return { restore: r };
}

/** PROTOCOL-2.md, "Undo This Turn": the turn and every one after leave the thread for an "(undone)" branch beside it;
 *  the files go back from its checkpoint; its words go into the draft when that is empty. */
function undoTurn(m: Inside, t: MockThread, entryId?: string): P.UndoTurnReply {
  if (busy(t)) throw new EngineError('conflict', 'working');
  let k = -1;
  for (let i = t.entries.length - 1; i >= 0; i--) {
    const e = t.entries[i];
    // r26-helpers (C6): a wake turn's `helpers-told` notice starts a turn of its own, as her message does.
    if (entryId ? e.id === entryId : startsTurn(e)) {
      k = i;
      break;
    }
  }
  if (k < 0) throw new EngineError('not-found', entryId ?? 'no message');
  const u = t.entries[k];
  if (!startsTurn(u)) throw new EngineError('bad-request', 'not one of the person\'s messages');
  const turns = t.entries.slice(k).filter(startsTurn).length;
  let files: P.UndoTurnReply['files'] = 'none';
  let restore: P.Restore | undefined;
  if (u.checkpoint && project(m, t)?.isGit) {
    // Taken before the thread moved to a worktree: in another checkout, so the files are left as they are.
    if (t.entries.slice(k + 1).some((e) => e.type === 'notice' && e.notice === 'worktree-made')) files = 'elsewhere';
    else {
      const before = t.cps?.get(u.checkpoint) ?? [];
      restore = { id: uid('r'), at: m.now(), checkpoint: u.checkpoint, entryId: u.id, undone: false };
      (t.cps ??= new Map()).set(restore.id, clone(t.files));
      setFiles(m, t, before);
      (t.restores ??= []).push(restore);
      files = 'restored';
    }
  }
  const b = fork(m, t, t.entries.length, u.id);
  // Every entry under its own id (PROTOCOL-2.md), as the engine keeps them.
  b.entries = clone(t.entries);
  b.shell.title = t.shell.title.endsWith(' (undone)') ? t.shell.title : `${t.shell.title} (undone)`;
  b.shell.undoneAt = m.now();
  if (t.shell.worktree) b.shell.worktree = { ...t.shell.worktree };
  m.touch(b);
  t.entries = t.entries.slice(0, k);
  let draft: string | undefined;
  if (u.type === 'user' && u.text.trim() && !t.draft?.trim()) draft = t.draft = u.text;
  m.notice(t, 'turn-undone', { detail: b.shell.id, ...(restore ? { restoreId: restore.id } : {}) });
  t.shell.attention = { kind: 'none', at: m.now() };
  m.emit('entries.reset', { threadId: t.shell.id });
  m.touch(t);
  return { branchId: b.shell.id, turns, files, ...(restore ? { restore } : {}), ...(draft ? { draft } : {}) };
}

function slug(s: string) {
  return s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 40) || 'thread';
}
function isolate(m: Inside, t: MockThread, base?: string, carry?: boolean) {
  const pr = project(m, t);
  if (!pr) return;
  const branch = `lumen/${slug(t.shell.title)}`;
  t.shell.worktree = { path: `${pr.path}/.lumen/worktrees/${t.shell.id}`, branch, base: base ?? pr.branch ?? 'main' };
  t.shell.ahead = 0;
  t.commits = [];
  if (!carry) {
    t.files = [];
    delete t.shell.change;
    m.emit('review', { threadId: t.shell.id });
  }
  m.notice(t, 'worktree-made', { detail: branch });
  m.touch(t);
}

function commitsOf(m: Inside, t: MockThread): P.Commit[] {
  if (t.commits) return t.commits;
  const now = m.now();
  const n = t.shell.ahead ?? 0;
  t.commits = Array.from({ length: n }, (_, i) => ({ id: `${(0xa1b2c3 + i).toString(16)}`.padEnd(40, '0'), short: (0xa1b2c3 + i).toString(16), subject: i ? 'Read the monthly window from Cursor and OpenCode' : 'Show the monthly window in the meter', at: now - (i + 1) * 1_800_000, author: 'Sam' }));
  return t.commits;
}
function gitOf(m: Inside, st: Work, t: MockThread): P.GitState {
  const g = st.git.get(t.shell.projectId ?? '') ?? { isGit: false, ahead: 0, behind: 0, dirty: false, gh: 'missing' as const };
  const wt = t.shell.worktree;
  if (!wt) return g;
  return { ...g, branch: wt.branch, ...(st.pushed.has(t.shell.id) ? { upstream: `origin/${wt.branch}` } : { upstream: undefined }), ahead: st.pushed.has(t.shell.id) ? 0 : commitsOf(m, t).length, behind: 0, dirty: t.files.length > 0 };
}
function gitChanged(m: Inside, st: Work, t: MockThread) {
  const g = st.git.get(t.shell.projectId ?? '');
  if (g && t.shell.projectId) m.emit('git', { projectId: t.shell.projectId, git: g });
}

// ---------- @ files and search ----------
const FILES = [
  'README.md',
  'package.json',
  'src/store.ts',
  'src/list.ts',
  'src/row.ts',
  'src/settings.ts',
  'src/usage/UsageMeter.kt',
  'src/usage/LeftOrUsed.kt',
  'src/usage/LimitWindow.kt',
  'Server/lumen-server.py',
  'Server/test_limits.py',
  'Server/testdata/limits.json',
  'Relay/lumen_relay.py',
  'Relay/test_lumen_relay.py',
  'Docs/usage.md',
  'Docs/release-checklist.md',
  'Translations/Localizable.xcstrings',
  'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/store/Limits.kt',
  'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/store/UsageStore.kt',
  'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/ui/settings/UsagePage.kt',
];
function filesFor(m: Inside, projectId: string | undefined): string[] {
  const pr = m.w.projects.find((x) => x.id === projectId);
  if (!pr) return [];
  const worst = m.w.threads.some((t) => t.shell.title.length > 90);
  return worst
    ? [...FILES, 'ドキュメント/設定/はじめに.md', 'aleksandra/relay-retry-backoff-with-full-jitter-and-a-30s-cap-after-cloudflare-restarts/a-very-long-folder-name-that-never-ends/and-a-file-name-just-as-long-as-the-folder-it-sits-in.ts', ...Array.from({ length: 400 }, (_, i) => `generated/part-${i}.ts`)]
    : FILES;
}
/** Best first: the name starting with the query, then the name containing it, then the path holding its letters in order. */
function findFiles(m: Inside, p: Record<string, unknown>): string[] {
  need(m, 'search');
  const lim = Math.max(1, Math.min(50, p.limit as number));
  const projectId = (p.projectId as string | undefined) ?? (p.threadId ? m.thread(p.threadId as string).shell.projectId : undefined);
  const q = String(p.query).toLowerCase();
  const all = filesFor(m, projectId);
  if (!q) return all.slice(0, lim);
  const scored: [number, string][] = [];
  for (const f of all) {
    const l = f.toLowerCase();
    const name = l.slice(l.lastIndexOf('/') + 1);
    let s = name.startsWith(q) ? 3 : name.includes(q) ? 2 : l.includes(q) ? 1.5 : 0;
    if (!s) {
      let i = 0;
      for (const c of l) if (c === q[i]) i++;
      if (i === q.length) s = 1;
    }
    if (s) scored.push([s - l.length / 1e4, f]);
  }
  return scored.sort((a, b) => b[0] - a[0]).slice(0, lim).map((x) => x[1]);
}

function search(m: Inside, query: string, limit: number): P.SearchHit[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const lim = Math.max(1, Math.min(50, limit));
  const hits: (P.SearchHit & { s: number })[] = [];
  const cut = (text: string, i: number) => {
    const a = Math.max(0, i - 40);
    const b = Math.min(text.length, i + 80);
    return (a ? '…' : '') + text.slice(a, b).replace(/\s+/g, ' ').trim() + (b < text.length ? '…' : '');
  };
  // As the engine: every word, anywhere (round 9: it matched the words as one phrase).
  const ws = q.split(/\s+/).filter(Boolean);
  const all = (text: string) => { const l = text.toLowerCase(); return ws.every((w) => l.includes(w)); };
  for (const t of m.threads.values()) {
    const title = t.shell.title;
    if (all(title)) hits.push({ threadId: t.shell.id, title, snippet: title, at: t.shell.updatedAt, s: 2 + t.shell.updatedAt / 1e14 });
    // What was said: the newest match in the thread.
    for (let i = t.entries.length - 1; i >= 0; i--) {
      const e = t.entries[i];
      if (e.type === 'notice' || !all(e.text)) continue;
      const k = e.text.toLowerCase().indexOf(ws[ws.length - 1]);
      hits.push({ threadId: t.shell.id, entryId: e.id, title, snippet: cut(e.text, k), at: e.at, saidBy: e.type === 'user' ? 'user' : 'agent', ...(e.type === 'agent' ? { agentId: e.agentId } : {}), s: 1 + e.at / 1e14 });
      break;
    }
  }
  return hits
    .sort((a, b) => b.s - a.s)
    .slice(0, lim)
    .map(({ s: _s, ...h }) => h);
}

export { lineCount };

/** remote.set with a relay (RELAY.md): its address kept, said reached while the listener is on. */
export function relaySet(eng: MockEngine, r: P.RemoteState, address: string, enabled?: boolean): P.RemoteState {
  const a = address.trim();
  if (a && !/^(wss?:\/\/)?[A-Za-z0-9.\-:[\]]+$/.test(a)) throw new EngineError('bad-request', 'not a relay address');
  const written = a.replace(/^wss:\/\//, '').replace(/:443$/, '');
  let changed = false;
  if (!a && r.relay) {
    delete r.relay;
    changed = true;
  } else if (a && r.relay?.address !== written) {
    r.relay = { address: written, hostId: 'k7q2mz4xwa3pb6rj5tn2lc7yde4hs2qa', reach: r.enabled ? 'online' : 'off' };
    changed = true;
  }
  if (typeof enabled === 'boolean' && r.enabled !== enabled) {
    eng.setRemoteListening(enabled);
    changed = true;
  }
  if (changed) eng.remoteChanged();
  return r;
}
