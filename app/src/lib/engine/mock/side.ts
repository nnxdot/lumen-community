// Side chats, second opinions and gists in the MockEngine (PROTOCOL-2.md, "Side chats and second opinions" and
// "Sharing a thread"), as lumen-engine does them: a side thread of its own beside a thread, never in the lists (its
// shell goes out as `side`), at Plan, answering from what the thread said; a gist made through a stand-in of `gh`.
// Loaded the first time one of these methods is called. Nothing here touches a network or a disk.
import type * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import { blankShell, uid, type Act, type MockThread, type World } from './world';

/** What this module reaches inside the MockEngine. */
interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  runs: Map<string, unknown>;
  opened: Set<string>;
  now(): number;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  thread(id: string): MockThread;
  entry(t: MockThread, e: P.Entry): void;
  start(t: MockThread, acts: Act[], fresh: boolean): void;
  stop(t: MockThread): void;
  sideActs?: (t: MockThread, text: string) => Act[] | undefined;
  /** The checkers: what `thread.gist` answers (`missing` and `signed-out` say why it can't). */
  gistGh?: 'ready' | 'missing' | 'signed-out';
  gists?: Map<string, string>;
}

const OPINION_ASK = 'What do you think of this reply?';
const SIDE_CHAT = 'Side chat';
/** R29 (138): the most side chats a thread keeps (SIDE_CHATS_MOST). */
export const CHATS_MOST = 5;

/** R29 (138): a side chat's title from what was first asked in it (side.rs `first_words`). */
export function firstWords(text: string): string {
  const line = (text.split('\n').map((l) => l.trim()).find(Boolean) ?? '').split(/\s+/).filter(Boolean).join(' ');
  if ([...line].length <= 80) return line;
  let cut = [...line].slice(0, 80).join('');
  const sp = cut.lastIndexOf(' ');
  if (sp > 40) cut = cut.slice(0, sp);
  return cut.replace(/[\s,.]+$/, '') + '\u2026';
}
const ORDER: Record<string, string[]> = {
  claude: ['codex', 'antigravity', 'cursor', 'opencode', 'muse'],
  codex: ['claude', 'antigravity', 'cursor', 'opencode', 'muse'],
  antigravity: ['claude', 'codex', 'cursor', 'opencode', 'muse'],
};

function owner(m: Inside, id: string) {
  const t = m.thread(id);
  if (t.shell.sideOf) throw new EngineError('conflict', 'a side chat has no side chats of its own');
  return t;
}
function sidesOf(m: Inside, ownerId: string) {
  return [...m.threads.values()].filter((t) => t.shell.sideOf?.threadId === ownerId).sort((a, b) => a.shell.createdAt - b.shell.createdAt);
}

function make(m: Inside, src: MockThread, kind: 'chat' | 'opinion', entryId?: string, agentId?: string): MockThread {
  const now = m.now();
  const s = src.shell;
  const t: MockThread = {
    shell: blankShell(
      uid('t'),
      {
        agentId: agentId ?? s.agentId,
        machineId: s.machineId,
        ...(s.projectId ? { projectId: s.projectId } : {}),
        ...(!agentId || agentId === s.agentId ? { ...(s.model ? { model: s.model } : {}), ...(s.effort ? { effort: s.effort } : {}) } : {}),
        ...(s.worktree ? { worktree: s.worktree } : {}),
        title: kind === 'chat' ? SIDE_CHAT : 'Second opinion',
        access: 'plan',
        lumenTools: false,
        sideOf: { threadId: s.id, kind, ...(entryId ? { entryId } : {}) },
      },
      now,
    ),
    entries: [],
    pending: [],
    queue: [],
    files: [],
    allowed: new Set(),
  };
  m.threads.set(t.shell.id, t);
  m.emit('shell', { thread: t.shell });
  return t;
}

function remove(m: Inside, id: string) {
  const t = m.thread(id);
  const of = t.shell.sideOf;
  if (!of) throw new EngineError('not-found', 'no such side chat');
  m.stop(t);
  m.threads.delete(id);
  m.opened.delete(id);
  m.emit('side.gone', { threadId: of.threadId, id });
}

/** The thread's words a made-up answer quotes from: its last reply's first sentence. */
function lastReply(src: MockThread | undefined, entryId?: string) {
  const es = src?.entries ?? [];
  const e = entryId ? es.find((x) => x.id === entryId) : [...es].reverse().find((x) => x.type === 'agent' && x.state !== 'working');
  return e?.type === 'agent' ? e : undefined;
}
const sentence = (s: string) => (s.replace(/\s+/g, ' ').trim().match(/^(.{1,160}?[.!?])(\s|$)/)?.[1] ?? s.slice(0, 160)).trim();

/** What a side thread's agent does with a message: it reads, and answers. */
function acts(m: Inside, t: MockThread, text: string): Act[] {
  const of = t.shell.sideOf!;
  // R29 (138): titled with the first words asked in it.
  if (of.kind === 'chat' && t.shell.title === SIDE_CHAT && firstWords(text)) {
    t.shell.title = firstWords(text);
    m.emit('shell', { thread: t.shell });
  }
  const src = m.threads.get(of.threadId);
  const reply = lastReply(src, of.entryId);
  const file = reply?.steps.find((s) => s.path)?.path ?? 'README.md';
  const did = reply ? sentence(reply.text) : '';
  if (of.kind === 'opinion' && text === OPINION_ASK) {
    return [
      { t: 'think', ms: 500 },
      { t: 'read', path: file, ms: 400 },
      { t: 'search', detail: 'callers of the change', ms: 400 },
      {
        t: 'say',
        text: `Mostly right, with two things to check before you merge.\n\n1. \`${file}:42\`: the new branch returns before the cache is written, so a second call reads the old value. Write it first, then return.\n2. Nothing tests the empty case. A test with no items would have caught the off-by-one at line 58.\n\nThe rest reads well${did ? `: “${did}” is what it did, and it did it.` : '.'}`,
      },
    ];
  }
  const q = text.toLowerCase();
  const answer = q.includes('left')
    ? `Two things are left: the test for the empty case, and the note in \`${file}\` that says what the retry does.`
    : q.includes('why')
      ? `It went this way because the old code read the setting on every call. Reading it once in \`${file}\` keeps each call fast, and the setting can't change while it runs.`
      : did
        ? `So far: ${did} It read \`${file}\` first and changed nothing else.`
        : `It hasn't replied yet, so there is nothing to go on beyond what you asked it.`;
  return [{ t: 'think', ms: 400 }, { t: 'read', path: file, ms: 300 }, { t: 'say', text: answer }];
}

export function install(m: Inside) {
  m.sideActs ??= (t, text) => (t.shell.sideOf ? acts(m, t, text) : undefined);
}

export async function handle(m: Inside, method: P.Method, p: Record<string, unknown>): Promise<unknown> {
  install(m);
  switch (method) {
    case 'side.open': {
      const src = owner(m, p.threadId as string);
      const old = sidesOf(m, src.shell.id).filter((t) => t.shell.sideOf?.kind === 'chat');
      // R29 (138): asked again, the newest; fresh, a new one, the ones before kept: the empty ones go, then the oldest
      // not working past five.
      if (!p.fresh && old.length) return { side: old[old.length - 1].shell };
      const made = make(m, src, 'chat');
      const empty = old.filter((t) => !t.entries.length && !m.runs.has(t.shell.id));
      const kept = old.filter((t) => !empty.includes(t));
      const extra = Math.max(0, kept.length + 1 - CHATS_MOST);
      for (const t of [...empty, ...kept.filter((t) => !m.runs.has(t.shell.id)).slice(0, extra)]) remove(m, t.shell.id);
      return { side: made.shell };
    }
    case 'side.list':
      return { sides: sidesOf(m, owner(m, p.threadId as string).shell.id).map((t) => t.shell) };
    case 'side.opinion': {
      const src = owner(m, p.threadId as string);
      const reply = lastReply(src, p.entryId as string | undefined);
      if (!reply) throw new EngineError(p.entryId ? 'not-found' : 'conflict', p.entryId ? 'no such reply' : 'there is no finished reply to read yet');
      if (reply.state === 'working') throw new EngineError('conflict', 'that reply is still working');
      const ready = (id: string) => m.w.agents.some((a) => a.id === id && a.installed && !a.bot && !a.problem);
      const own = src.shell.agentId;
      let agent = p.agentId as string | undefined;
      if (agent && !ready(agent)) throw new EngineError('unavailable', `${agent} is not installed`);
      agent ??= (ORDER[own] ?? ['claude', 'codex', 'antigravity', 'cursor', 'opencode', 'muse']).find((a) => a !== own && ready(a)) ?? m.w.agents.find((a) => a.id !== own && ready(a.id))?.id ?? own;
      const t = make(m, src, 'opinion', reply.id, agent);
      const name = m.w.agents.find((a) => a.id === agent)?.name ?? agent;
      t.shell.title = `${name}’s second opinion`;
      m.entry(t, { type: 'user', id: uid('u'), at: m.now(), text: OPINION_ASK });
      m.start(t, acts(m, t, OPINION_ASK), true);
      return { side: t.shell };
    }
    case 'side.remove':
      remove(m, p.id as string);
      return {};
    case 'thread.gist': {
      const t = m.thread(p.id as string);
      const gh = m.gistGh ?? 'ready';
      if (gh === 'missing') throw new EngineError('unavailable', "GitHub's gh is not installed on this computer, so no gist can be made");
      if (gh === 'signed-out') throw new EngineError('unavailable', "GitHub isn't signed in on this computer: sign in from Settings → Devices");
      const gists = (m.gists ??= new Map());
      const had = gists.get(t.shell.id);
      const gid = had ?? uid('g').replace(/[^a-z0-9]/gi, '').toLowerCase();
      gists.set(t.shell.id, gid);
      return { url: `https://gist.github.com/sam/${gid}`, public: !!p.public, ...(had ? { updated: true } : {}) };
    }
  }
  throw new EngineError('bad-request', method);
}
