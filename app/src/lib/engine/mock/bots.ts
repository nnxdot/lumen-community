// Lumi and bots in the MockEngine (docs/BOTS.md): bots.get, put, remove, pause, bot.send, mention, fresh and
// activity, as lumen-engine does them. Loaded the first time one is called, so the browser's first script does not
// carry it. A bot's conversation is a mock thread the lists never see (its shell goes out as the bot); a job answers
// from the world as it is, with one tool step and one activity row. The demo's Lumi is on, with a morning's chat as
// round 9's drawing has it (the threads she speaks of as cards, a limit line); the worst data has twelve bots, every
// state a row can be in, at their longest. Round 9: the last thing said, search, a secret asked for, quick answers.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import { blankShell, uid, type Act, type MockThread, type World } from './world';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  opened: Set<string>;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  entry(t: MockThread, e: P.Entry): void;
  start(t: MockThread, acts: Act[], fresh: boolean): void;
  stop(t: MockThread): void;
  now(): number;
  botThreads?: Set<string>;
  botShell?: (s: P.ThreadShell) => void;
  botEnded?: (t: MockThread, e: P.AgentEntry | undefined) => void;
  bots?: State;
}

interface Job {
  kind: P.BotJobKind;
  about?: string;
  aside?: string;
  /** Round 13: the job's id in its activity, what began it and when. */
  id: string;
  said: string;
  at: number;
}
interface State {
  list: P.Bot[];
  starts: Map<string, number[]>;
  paused: boolean;
  made: boolean;
  activity: Map<string, P.BotActivity[]>;
  jobs: Map<string, Job>;
  unread: Map<string, number>;
}

const bad = (m: string) => new EngineError('bad-request', m);
const H = 3_600_000;
const M = 60_000;
const LUMI_BRIEF =
  'You are Lumi, my helper in Lumen. When I ask you to coordinate work, carry it through within your permissions. Use ask_thread for a clear destination and report the actual reply. Ask only for missing decisions. Keep updates brief and specific.';

function setOf(w: World): 'demo' | 'worst' | null {
  if (w.projects.some((p) => p.id === 'p-lumen' && p.name === 'lumen')) return 'demo';
  if (w.projects[0]?.name.startsWith('lumen-relay-staging')) return 'worst';
  return null;
}

function conversation(m: Inside, b: P.Bot): MockThread {
  const t: MockThread = {
    shell: blankShell(b.threadId, { agentId: b.agentId, machineId: m.w.machineId, access: b.access, title: b.name, ...(b.model ? { model: b.model } : {}) }, m.now()),
    entries: [],
    pending: [],
    queue: [],
    files: [],
    allowed: new Set(),
  };
  m.threads.set(t.shell.id, t);
  m.botThreads!.add(t.shell.id);
  return t;
}

function view(m: Inside, b: P.Bot): P.Bot {
  const st = m.bots!;
  const now = m.now();
  const s = (st.starts.get(b.id) ?? []).filter((x) => now - x < 24 * H);
  const t = m.threads.get(b.threadId);
  const out: P.Bot = { ...b, runsHour: s.filter((x) => now - x < H).length, runsDay: s.length, run: t?.shell.run ?? 'idle' };
  delete out.pendingId;
  delete out.unread;
  delete out.unreadCount;
  const pd = t?.pending[0];
  if (pd) out.pendingId = pd.id;
  if (t?.shell.unread) {
    out.unread = true;
    out.unreadCount = Math.max(1, st.unread.get(b.id) ?? 1);
  }
  return out;
}
const stateOf = (m: Inside): P.BotsState => ({ bots: m.bots!.list.map((b) => view(m, b)), paused: m.bots!.paused });

function make(m: Inside, p: P.BotPut, lumi = false): P.Bot {
  const st = m.bots!;
  if (st.list.length >= 20) throw new EngineError('conflict', 'at most 20 bots');
  const name = p.name?.trim();
  if (!name) throw bad('a bot needs a name');
  if (st.list.some((b) => b.name.toLowerCase() === name.toLowerCase())) throw new EngineError('conflict', 'name taken');
  const agentId = p.agentId ?? 'claude';
  if (!m.w.agents.some((a) => a.id === agentId)) throw new EngineError('not-found', agentId);
  const b: P.Bot = {
    id: uid('b'),
    name,
    face: p.face ?? { color: '#3a5aa8', initials: name[0].toUpperCase() },
    agentId,
    ...(p.model ? { model: p.model } : {}),
    ...(p.effort ? { effort: p.effort } : {}),
    brief: p.brief ?? '',
    access: p.access ?? 'plan',
    caps: p.caps ?? { hour: 10, day: 60 },
    on: p.on ?? true,
    watch: p.watch ?? { scope: 'none', needs: true, fails: true, finishes: false },
    threadId: uid('t'),
    ...(lumi ? { lumi: true } : {}),
    createdAt: m.now(),
    order: st.list.length,
    run: 'idle',
    runsHour: 0,
    runsDay: 0,
  };
  st.list.push(b);
  conversation(m, b);
  return b;
}

function init(m: Inside): State {
  if (m.bots) return m.bots;
  const st: State = { list: [], starts: new Map(), paused: false, made: false, activity: new Map(), jobs: new Map(), unread: new Map() };
  m.bots = st;
  m.botThreads = new Set();
  m.botShell = (s) => {
    const b = st.list.find((x) => x.threadId === s.id);
    if (b) m.emit('bot', { bot: view(m, b) });
  };
  m.botEnded = (t, e) => ended(m, t, e);
  const set = setOf(m.w);
  if (set === 'demo') seedDemo(m);
  if (set === 'worst') seedWorst(m);
  return st;
}

/** The demo's Lumi, on, with this morning's chat and activity as round 9's drawing has it, and Scout, off. */
function seedDemo(m: Inside) {
  const st = m.bots!;
  st.made = true;
  const now = m.now();
  const lumi = make(m, { name: 'Lumi', face: { color: '#7c3aed', initials: 'L' }, agentId: 'claude', brief: LUMI_BRIEF, access: 'plan', on: true, watch: { scope: 'all', needs: true, fails: true, finishes: false, limitPct: 80 } }, true);
  const scout = make(m, { name: 'Scout', face: { color: '#3f7d5b', initials: 'SC' }, agentId: 'codex', brief: 'You review pull requests before I look. Point at the riskiest line first.', access: 'plan', on: false });
  const t = m.threads.get(lumi.threadId)!;
  const at = (ago: number) => now - ago;
  const mine = [...m.threads.values()].filter((x) => !m.botThreads!.has(x.shell.id));
  const need = mine.filter((x) => x.shell.attention.kind === 'request' || x.shell.attention.kind === 'question');
  const failed = mine.filter((x) => x.shell.attention.kind === 'failure');
  const cards = [...need.slice(0, 2), ...failed.slice(0, 1)].map((x) => x.shell.id);
  const a1 = uid('a');
  t.entries.push(
    { type: 'user', id: uid('u'), at: at(48 * M), text: 'What needs me this morning?' },
    {
      type: 'agent',
      id: a1,
      at: at(48 * M),
      agentId: 'claude',
      state: 'done',
      text: `${need.length === 1 ? '1 thread needs' : `${need.length} threads need`} you, and ${failed.length} failed overnight.`,
      steps: [
        { id: uid('s'), kind: 'tool', state: 'ok', startedAt: at(48 * M), ms: 380, title: 'mcp__lumen__list_threads', detail: `${mine.length} threads` },
        { id: uid('s'), kind: 'tool', state: 'ok', startedAt: at(48 * M - 400), ms: 210, title: 'mcp__lumen__list_inbox', detail: `${need.length} waiting` },
      ],
      workedMs: 6_400,
    },
    { type: 'notice', id: uid('n'), at: at(48 * M), notice: 'bot-watch', bot: { botId: lumi.id, kind: 'parts', entryId: a1, threads: cards } },
    { type: 'notice', id: uid('n'), at: at(12 * M), notice: 'bot-watch', bot: { botId: lumi.id, kind: 'limit', agentId: 'claude', window: '5h', pct: 82 } },
    { type: 'user', id: uid('u'), at: at(10 * M), text: 'Watch the relay tests and tell me when they pass.' },
    { type: 'agent', id: uid('a'), at: at(10 * M), agentId: 'claude', state: 'done', text: "On it. I'll tell you when they finish.", steps: [], workedMs: 2_100 },
  );
  t.shell.updatedAt = at(10 * M);
  b(lumi).last = { text: "On it. I'll tell you when they finish.", at: at(10 * M), by: 'bot' };
  b(scout).last = { text: 'Check the nightly build each morning.', at: at(4 * 24 * 60 * M), by: 'you' };
  st.starts.set(lumi.id, [at(48 * M), at(10 * M)]);
  // Round 13: this morning's log as computer-bot-activity.png has it: what Lumi told her, the jobs it ran with their
  // calls (one refused), the changes it saw and kept to itself, and yesterday's mention, settings change and finish.
  const byTitle = (t: string) => mine.find((x) => x.shell.title === t)?.shell.id;
  const midnight = new Date(now).setHours(0, 0, 0, 0);
  const today = (ago: number) => Math.max(now - ago, midnight + (200 * M - ago) / 60);
  const yday = (h: number, mn: number) => midnight - 24 * H + h * H + mn * M;
  const nightly = byTitle('Nightly build: retry the signer') ?? failed[0]?.shell.id;
  const relay = byTitle('Fix relay retry backoff') ?? need[0]?.shell.id;
  const limits = byTitle('Monthly limits in the meter');
  const undo = byTitle('Undo copies the whole session');
  const row = (at: number, x: Partial<P.BotActivity>): P.BotActivity => ({ id: uid('ba'), botId: lumi.id, at, tool: 'tell', outcome: 'ok', jobThreadId: lumi.threadId, kind: 'chat', ...x });
  const note = (kind: P.BotNoteKind, tid: string | undefined, x: Partial<P.BotNote> = {}): P.BotNote => ({ botId: lumi.id, kind, ...(tid ? { threadId: tid, title: m.threads.get(tid)?.shell.title } : {}), ...x });
  const j1 = uid('j');
  const j2 = uid('j');
  const j3 = uid('j');
  const seen = mine.filter((x) => x.shell.id !== nightly && x.shell.id !== relay).slice(0, 6).map((x) => x.shell.id);
  st.activity.set(lumi.id, [
    row(today(8 * M), { what: 'told', threadId: nightly, note: note('failed', nightly, { agentId: 'codex', text: 'notarytool: The keychain is locked' }) }),
    row(today(10 * M), { tool: 'job', what: 'job', jobId: j2, said: 'Watch the relay tests and tell me when they pass.', ms: 4_100, agentId: 'claude', usd: 0.03, calls: 3 }),
    row(today(10 * M) - 1_000, { tool: 'ask_thread', outcome: 'refused', refused: 'level', jobId: j2, threadId: relay }),
    row(today(10 * M) - 2_000, { tool: 'read_thread', jobId: j2, threadId: relay }),
    row(today(10 * M) - 3_000, { tool: 'list_threads', jobId: j2 }),
    row(today(29 * M), { what: 'told', threadId: relay, note: note('needs', relay, { agentId: 'codex', text: 'asks to run a command' }) }),
    row(today(46 * M), { what: 'told', note: note('limit', undefined, { agentId: 'claude', window: '5h', pct: 82 }) }),
    row(today(48 * M), { tool: 'job', what: 'job', jobId: j1, said: 'What needs me this morning?', ms: 6_400, agentId: 'claude', usd: 0.04, calls: 2 }),
    row(today(48 * M) - 400, { tool: 'list_inbox', jobId: j1 }),
    row(today(48 * M) - 800, { tool: 'list_threads', jobId: j1 }),
    ...seen.flatMap((tid, i) => [row(today(55 * M + i * 11 * M), { tool: 'saw', what: 'saw', threadId: tid, note: note('finished', tid) }), ...(i < 3 ? [row(today(60 * M + i * 11 * M), { tool: 'saw', what: 'saw', threadId: tid, note: note('finished', tid) })] : [])]),
    row(yday(18, 22), { tool: 'job', what: 'job', kind: 'mention', jobId: j3, threadId: limits, said: 'Is the meter right about monthly limits?', ms: 3_000, agentId: 'claude', usd: 0.02, calls: 2 }),
    row(yday(18, 22) - 1_000, { tool: 'read_thread', kind: 'mention', jobId: j3, threadId: limits }),
    row(yday(18, 22) - 2_000, { tool: 'list_threads', kind: 'mention', jobId: j3 }),
    row(yday(17, 3), { tool: 'set', what: 'set', set: { field: 'watch', from: 'projects:p-lumen', to: 'all' } }),
    row(yday(16, 40), { what: 'told', threadId: undo, note: note('finished', undo, { agentId: 'claude', text: '14 files changed' }) }),
  ]);
  function b(x: P.Bot) {
    return st.list.find((y) => y.id === x.id)!;
  }
}

/** The worst data: twelve bots, at their longest, in every state a row can be in. */
function seedWorst(m: Inside) {
  const st = m.bots!;
  st.made = true;
  const now = m.now();
  const long = 'Aleksandra’s release captain for the relay';
  const say =
    'The relay’s herd test failed again on build-box: 150 clients, 0.75 s deadline, and the third run timed out after Cloudflare restarted the tunnel at 04:12. I left the branch as it was.';
  const spec: [string, string, string, Partial<P.Bot>, P.BotLast | undefined, number][] = [
    [long, '#7c3aed', 'AR', { on: true }, { text: say, at: now - 3 * M, by: 'bot' }, 128],
    ['Lumi', '#6d52a8', 'L', { on: true }, { text: 'Fix relay retry backoff with full jitter and a thirty second cap after Cloudflare restarts needs you.', at: now - 40 * M, by: 'line' }, 3],
    ['Scout', '#3f7d5b', 'SC', { on: false }, { text: 'Review every pull request on lumen-relay-staging before I look, and point at the riskiest line first.', at: now - 26 * H, by: 'you' }, 0],
    ['مساعد', '#3a5aa8', 'م', { on: true }, { text: 'راجعت الفرع ولم أجد شيئاً يحتاجك الآن.', at: now - 3 * 24 * H, by: 'bot' }, 0],
    ['Q', '#2b2f36', 'Q', { on: true }, undefined, 0],
    ['Nightly', '#9a6a1a', 'NB', { on: true }, { text: 'Claude Code has used 97% of its 5-hour limit.', at: now - 9 * 24 * H, by: 'line' }, 1],
    ['Patcher', '#b55a34', 'P', { on: true, secret: { id: 'sk-w1', name: 'CLOUDFLARE_API_TOKEN_FOR_THE_STAGING_ACCOUNT', purpose: 'To restart the staging tunnel when the herd test finds it down, and read its logs from the last day.' } }, { text: 'Restart the staging tunnel if it is down.', at: now - 5 * M, by: 'you' }, 0],
    ['Gatekeeper', '#a04a26', 'GK', { on: true, stuckSince: now - 7 * M }, { text: 'Watch the herd test.', at: now - 9 * M, by: 'you' }, 0],
    ['Drafts', '#56606b', 'D', { on: true, agentId: 'acp:fox' }, { text: 'Write the release notes for 1.0.10 from the merged pull requests.', at: now - 2 * H, by: 'you' }, 0],
    ['Night owl', '#3f7d5b', 'NO', { on: false }, { text: 'Turned off until the relay is moved.', at: now - 40 * 24 * H, by: 'line' }, 0],
    ['Ops', '#2b2f36', 'OP', { on: true }, { text: 'All quiet.', at: now - 61 * M, by: 'bot' }, 0],
    ['Archivist', '#3a5aa8', 'AV', { on: true }, { text: 'Kept a note of every decision from this week in memory.', at: now - 6 * 24 * H, by: 'bot' }, 0],
  ];
  for (const [name, color, initials, extra, last, unread] of spec) {
    const x = make(m, { name, face: { color, initials }, agentId: (extra.agentId as string) ?? 'claude', brief: '', access: 'plan', on: extra.on ?? true });
    const rec = st.list.find((y) => y.id === x.id)!;
    if (last) rec.last = last;
    if (extra.secret) rec.secret = extra.secret;
    // Working with no progress: its conversation's state alone, no run (nothing ticks in the worst data).
    if (extra.stuckSince) {
      rec.stuckSince = extra.stuckSince;
      m.threads.get(x.threadId)!.shell.run = 'working';
    }
    if (unread) {
      st.unread.set(x.id, unread);
      m.threads.get(x.threadId)!.shell.unread = true;
    }
    const t = m.threads.get(x.threadId)!;
    if (last) t.entries.push(last.by === 'you' ? { type: 'user', id: uid('u'), at: last.at, text: last.text } : last.by === 'bot' ? { type: 'agent', id: uid('a'), at: last.at, agentId: rec.agentId, state: 'done', text: last.text, steps: [], workedMs: 4_000 } : { type: 'notice', id: uid('n'), at: last.at, notice: 'bot-watch', bot: { botId: x.id, kind: 'limit', agentId: 'claude', window: '5h', pct: 97 } });
  }
  // The first: a long conversation, its answer with five thread cards, a source and a stuck line.
  const first = st.list[0];
  const t = m.threads.get(first.threadId)!;
  const ids = [...m.threads.values()].filter((x) => !m.botThreads!.has(x.shell.id)).slice(0, 5).map((x) => x.shell.id);
  const a = uid('a');
  t.entries.unshift(
    { type: 'user', id: uid('u'), at: now - 30 * M, text: 'What happened overnight on lumen-relay-staging, and what needs me before the 10:00 release? Tell me which threads and which commands, in full.' },
    { type: 'agent', id: a, at: now - 30 * M, agentId: 'claude', state: 'done', text: say + '\n\nFive threads are involved. The longest one is waiting on `' + 'python3 -m unittest test_lumen_relay.RetryTests.test_backoff_doubles_with_full_jitter' + '`.', steps: [{ id: uid('s'), kind: 'tool', state: 'ok', startedAt: now - 30 * M, ms: 400, title: 'mcp__lumen__list_threads' }], workedMs: 64_000 },
    { type: 'notice', id: uid('n'), at: now - 30 * M, notice: 'bot-watch', bot: { botId: first.id, kind: 'parts', entryId: a, threads: ids, sources: [{ url: 'https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/', title: 'Cloudflare Tunnel: how connections are kept up when the tunnel restarts' }] } },
    { type: 'notice', id: uid('n'), at: now - 20 * M, notice: 'bot-watch', bot: { botId: first.id, kind: 'stuck', text: LONG_STUCK, minutes: 6 } },
  );
}
const LONG_STUCK = './Scripts/relay-herd.sh --clients 150 --deadline 0.75 --port 0 --keep-going-after-the-first-timeout';

/** What a bot says from the world as it is. */
function answer(m: Inside, kind: P.BotJobKind, about?: MockThread): string {
  const mine = [...m.threads.values()].filter((x) => !m.botThreads!.has(x.shell.id) && !x.shell.done);
  if (about) {
    const s = about.shell;
    const what =
      s.attention.kind === 'request'
        ? `is waiting for you to allow ${s.attention.detail ? `\`${s.attention.detail}\`` : 'something'}`
        : s.attention.kind === 'question'
          ? `has a question for you${s.attention.detail ? `: ${s.attention.detail}` : ''}`
          : s.attention.kind === 'failure'
            ? `failed${s.attention.detail ? `: ${s.attention.detail}` : ''}`
            : s.run === 'working'
              ? 'is working'
              : 'is idle';
    return `**${s.title || 'This thread'}** ${what}. I read its last entries; nothing in it is stuck that you need to change.`;
  }
  const need = mine.filter((x) => x.shell.attention.kind === 'request' || x.shell.attention.kind === 'question');
  const failed = mine.filter((x) => x.shell.attention.kind === 'failure');
  const working = mine.filter((x) => x.shell.run === 'working');
  const lines = [
    need.length ? `${need.length} ${need.length === 1 ? 'thread needs' : 'threads need'} you:` : 'Nothing needs you right now.',
    ...need.slice(0, 4).map((x) => `- **${x.shell.title || 'Untitled thread'}** ${x.shell.attention.kind === 'request' ? 'waits on a request' : 'has a question'}.`),
    failed.length ? `\n${failed.length} failed: ${failed.map((x) => `**${x.shell.title}**`).join(', ')}.` : '',
    working.length ? `\n${working.length} ${working.length === 1 ? 'is' : 'are'} working.` : '',
  ];
  return lines.filter(Boolean).join('\n') + (kind === 'asked' ? '' : '');
}

/** Round 9, lane voice: an answer for the ear (what `bot.say` asks of a job): a few short sentences, no marks. */
function spoken(m: Inside): string {
  const mine = [...m.threads.values()].filter((x) => !m.botThreads!.has(x.shell.id) && !x.shell.done);
  const need = mine.filter((x) => x.shell.attention.kind === 'request' || x.shell.attention.kind === 'question');
  if (!need.length) return 'Nothing needs you right now. I will tell you when something does.';
  const first = need[0].shell;
  const agent = m.w.agents.find((a) => a.id === first.agentId)?.name ?? 'An agent';
  const what = first.attention.kind === 'request' ? `${agent} wants to run ${first.attention.tool === 'run' || !first.attention.tool ? 'a command' : 'something'} in ${first.title || 'an untitled thread'}.` : `${agent} has a question in ${first.title || 'an untitled thread'}.`;
  return `${need.length === 1 ? 'One thread needs' : `${need.length === 2 ? 'Two' : need.length} threads need`} you. ${what} Do you want to allow it?`;
}

function job(m: Inside, b: P.Bot, text: string, kind: P.BotJobKind, about?: MockThread, attachments?: P.Attachment[], aloud = false, aside?: string): P.BotSendReply {
  const st = m.bots!;
  if (st.paused) return { started: false, refused: 'paused' };
  if (!b.on) return { started: false, refused: 'off' };
  const t = m.threads.get(b.threadId)!;
  if (t.shell.run === 'working' || t.shell.run === 'waiting') return { started: false, refused: 'busy' };
  const now = m.now();
  const starts = (st.starts.get(b.id) ?? []).filter((x) => now - x < 24 * H);
  if (starts.filter((x) => now - x < H).length >= b.caps.hour) return { started: false, refused: 'hour' };
  if (starts.length >= b.caps.day) return { started: false, refused: 'day' };
  const ag = m.w.agents.find((a) => a.id === b.agentId);
  if (!ag?.installed || ag.problem) return { started: false, refused: 'agent' };
  starts.push(now);
  st.starts.set(b.id, starts);
  const jobId = uid('j');
  st.jobs.set(t.shell.id, { kind, aside, ...(about ? { about: about.shell.id } : {}), id: jobId, said: kind === 'mention' ? text.split('\n\n').slice(1).join(' ') : text, at: now });
  m.entry(t, { type: 'user', id: uid('u'), at: now, text, ...(attachments?.length ? { attachments } : {}) });
  setLast(m, b, kind === 'mention' && about ? `About ${about.shell.title || 'Untitled thread'}: ${text.split('\n\n').slice(1).join(' ')}` : text, 'you');
  const tool = about ? 'read_thread' : 'list_threads';
  const a: P.BotActivity = { id: uid('ba'), botId: b.id, at: now, tool, outcome: 'ok', jobThreadId: t.shell.id, kind, ...(about ? { threadId: about.shell.id } : {}), jobId };
  st.activity.set(b.id, [a, ...(st.activity.get(b.id) ?? [])]);
  m.emit('bot.activity', { activity: a });
  const slow = /\bslow\b/i.test(text);
  const secret = /\bsecret\b/i.test(text);
  if (secret) {
    // A job that asks for a secret: the private field shows until the person answers (bot.secret).
    const rec = st.list.find((x) => x.id === b.id)!;
    rec.secret = { id: uid('sk'), name: 'STRIPE_SECRET_KEY', purpose: "To read last week's refunds." };
  }
  m.start(
    t,
    [
      { t: 'tool', title: `mcp__lumen__${tool}`, ms: 350, detail: about ? about.shell.title : `${[...m.threads.values()].filter((x) => !m.botThreads!.has(x.shell.id)).length} threads` },
      ...(slow ? ([{ t: 'say', text: "On it. I'll tell you when they finish." }, { t: 'wait', ms: 600_000 }] as Act[]) : aloud ? [{ t: 'say', text: spoken(m) } as Act] : secret ? ([{ t: 'say', text: 'I need STRIPE_SECRET_KEY to read the refunds. You can enter it privately above the message box.' }] as Act[]) : [{ t: 'say', text: answer(m, kind, about) } as Act]),
    ],
    true,
  );
  return { started: true };
}

function ended(m: Inside, t: MockThread, e: P.AgentEntry | undefined) {
  const st = m.bots!;
  const j = st.jobs.get(t.shell.id);
  if (!j) return;
  st.jobs.delete(t.shell.id);
  const about = j.about ? m.threads.get(j.about) : undefined;
  const b = st.list.find((x) => x.threadId === t.shell.id);
  if (b && e?.text.trim()) {
    setLast(m, b, e.text, 'bot');
    // The threads it spoke of, as cards under the answer.
    const ids = [...m.threads.values()].filter((x) => !m.botThreads!.has(x.shell.id) && (x.shell.attention.kind === 'request' || x.shell.attention.kind === 'question' || x.shell.attention.kind === 'failure')).slice(0, 3).map((x) => x.shell.id);
    if (j.kind !== 'mention' && e.state === 'done' && ids.length && e.id) m.entry(t, { type: 'notice', id: uid('n'), at: m.now(), notice: 'bot-watch', bot: { botId: b.id, kind: 'parts', entryId: e.id, threads: ids } });
  }
  if (b && !m.opened.has(t.shell.id)) st.unread.set(b.id, (t.shell.unread ? (st.unread.get(b.id) ?? 0) : 0) + 1);
  // Round 13: the job's own row in its activity, as the engine writes it.
  if (b) {
    const calls = (st.activity.get(b.id) ?? []).filter((x) => x.jobId === j.id && (x.what ?? 'call') === 'call').length;
    const row: P.BotActivity = { id: uid('ba'), botId: b.id, at: m.now(), tool: 'job', outcome: e?.state === 'failed' ? 'failed' : 'ok', jobThreadId: t.shell.id, ...(e?.id ? { jobEntryId: e.id } : {}), kind: j.kind, ...(j.about ? { threadId: j.about } : {}), what: 'job', jobId: j.id, said: j.said.replace(/\s+/g, ' ').trim().slice(0, 200), ms: Math.max(0, m.now() - j.at), agentId: b.agentId, calls, ...(e?.state === 'stopped' ? { stopped: true } : {}) };
    st.activity.set(b.id, [row, ...(st.activity.get(b.id) ?? [])]);
    m.emit('bot.activity', { activity: row });
  }
  if (j.kind === 'mention' && about && b && e?.text.trim()) {
    m.entry(about, { type: 'notice', id: uid('n'), at: m.now(), notice: 'bot-note', detail: j.said, ...(j.aside ? {relatedEntry:j.aside}:{}), bot: { botId: b.id, kind: 'answer', threadId: t.shell.id, text: e.text.trim().slice(0, 4000) } });
  }
}

/** Round 13: what of a bot's settings a put changed, as the engine's `set` rows say it. */
function changes(a: P.Bot, b: P.Bot): P.BotSetChange[] {
  const watch = (w: P.BotWatch) => {
    const ids = (w.scope === 'projects' ? w.projectIds : w.scope === 'threads' ? w.threadIds : undefined) ?? [];
    return ids.length ? `${w.scope}:${ids.join(',')}` : w.scope;
  };
  const pairs: [P.BotSetField, string, string][] = [
    ['on', String(a.on), String(b.on)],
    ['agent', a.agentId, b.agentId],
    ['model', a.model ?? '', b.model ?? ''],
    ['access', a.access, b.access],
    ['watch', watch(a.watch), watch(b.watch)],
    ['caps', `${a.caps.hour}/${a.caps.day}`, `${b.caps.hour}/${b.caps.day}`],
  ];
  return pairs.filter(([f, x, y]) => x !== y && !(f === 'model' && a.agentId !== b.agentId)).map(([field, from, to]) => ({ field, from, to }));
}

/** The last thing said in a bot's conversation, on one line. */
function setLast(m: Inside, b: P.Bot, text: string, by: P.BotLast['by']) {
  const line = text.replace(/[*`#>]/g, '').replace(/\s+/g, ' ').trim().slice(0, 200);
  if (!line) return;
  const rec = m.bots!.list.find((x) => x.id === b.id);
  if (rec) rec.last = { text: line, at: m.now(), by };
}

function find(m: Inside, id: unknown): P.Bot {
  const b = m.bots!.list.find((x) => x.id === id);
  if (!b) throw new EngineError('not-found', 'no such bot');
  return b;
}

export async function handle(m: Inside, method: string, p: Record<string, unknown>): Promise<unknown> {
  const st = init(m);
  switch (method) {
    case 'bots.get': {
      if (!st.made && !p.peek) {
        st.made = true;
        if (!st.list.length) {
          const agentId = ['claude', 'codex', 'fake'].find((id) => m.w.agents.some((a) => a.id === id && a.installed)) ?? m.w.agents[0]?.id ?? 'claude';
          make(m, { name: 'Lumi', face: { color: '#7c3aed', initials: 'L' }, agentId, brief: LUMI_BRIEF, access: 'plan', on: false, watch: { scope: 'all', needs: true, fails: true, finishes: false } }, true);
          m.emit('bots', { bots: stateOf(m) });
        }
      }
      return stateOf(m);
    }
    case 'bots.put': {
      const q = p as P.BotPut;
      if (!q.id) {
        const b = make(m, q);
        m.emit('bot', { bot: view(m, b) });
        return { bot: view(m, b) };
      }
      const b = find(m, q.id);
      if (q.name !== undefined) {
        const n = q.name.trim();
        if (!n) throw bad('name');
        if (st.list.some((x) => x.id !== b.id && x.name.toLowerCase() === n.toLowerCase())) throw new EngineError('conflict', 'name taken');
        b.name = n;
      }
      if (q.caps && (q.caps.hour < 1 || q.caps.day < 1 || q.caps.hour > q.caps.day)) throw bad('caps');
      if (q.agentId && q.agentId !== b.agentId) {
        b.agentId = q.agentId;
        delete b.model;
        delete b.effort;
      }
      if (q.model !== undefined) q.model ? (b.model = q.model) : delete b.model;
      if (q.effort !== undefined) q.effort ? (b.effort = q.effort) : delete b.effort;
      if (q.talk && (q.talk.stuckAfter < 1 || q.talk.stuckAfter > 60)) throw bad('stuckAfter');
      const before = structuredClone(b);
      for (const k of ['face', 'brief', 'access', 'caps', 'on', 'watch', 'order', 'talk'] as const) if (q[k] !== undefined) (b as unknown as Record<string, unknown>)[k] = q[k];
      for (const set of changes(before, b)) {
        const row: P.BotActivity = { id: uid('ba'), botId: b.id, at: m.now(), tool: 'set', outcome: 'ok', jobThreadId: b.threadId, kind: 'chat', what: 'set', set };
        st.activity.set(b.id, [row, ...(st.activity.get(b.id) ?? [])]);
        m.emit('bot.activity', { activity: row });
      }
      const t = m.threads.get(b.threadId);
      if (t) Object.assign(t.shell, { title: b.name, agentId: b.agentId, access: b.access });
      if (!b.on && t && (t.shell.run === 'working' || t.shell.run === 'waiting')) m.stop(t);
      m.emit('bot', { bot: view(m, b) });
      return { bot: view(m, b) };
    }
    case 'bots.remove': {
      const b = find(m, p.id);
      for (const id of [b.threadId, ...(b.earlier ?? [])]) {
        const t = m.threads.get(id);
        if (t) m.stop(t);
        m.threads.delete(id);
        m.botThreads!.delete(id);
      }
      st.list = st.list.filter((x) => x.id !== b.id);
      st.activity.delete(b.id);
      m.emit('bot.gone', { id: b.id });
      return {};
    }
    case 'bots.pause': {
      st.paused = !!p.paused;
      if (st.paused) for (const b of st.list) {
        const t = m.threads.get(b.threadId);
        if (t && (t.shell.run === 'working' || t.shell.run === 'waiting')) m.stop(t);
      }
      m.emit('bots', { bots: stateOf(m) });
      return stateOf(m);
    }
    case 'bot.send': {
      const b = find(m, p.id);
      const text = String(p.text ?? '').trim();
      if (!text) throw bad('text');
      return job(m, b, text, 'chat');
    }
    // Round 9, lane voice: what she says out loud in a call, and the call's line when she hangs up.
    case 'bot.say': {
      const b = find(m, p.id);
      const text = String(p.text ?? '').trim();
      if (!text || text.length > 4000) throw bad('text');
      return job(m, b, text, 'chat', undefined, undefined, true);
    }
    case 'bot.call': {
      const b = find(m, p.id);
      const since = Number(p.since);
      const now = m.now();
      if (!Number.isFinite(since) || since > now + 120_000 || since < now - 24 * H) throw bad('since');
      const t = m.threads.get(b.threadId);
      const seconds = Math.max(0, Math.floor((now - since) / 1000));
      if (t) m.entry(t, { type: 'notice', id: uid('n'), at: now, notice: 'bot-watch', bot: { botId: b.id, kind: 'call', since: Math.min(since, now), seconds } });
      const len = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
      setLast(m, b, `Call, ${len}`, 'line');
      m.emit('bot', { bot: view(m, b) });
      return {};
    }
    case 'bot.mention': {
      const b = find(m, p.botId);
      const about = m.threads.get(String(p.threadId));
      if (!about || m.botThreads!.has(about.shell.id)) throw new EngineError('not-found', 'no such thread');
      const text = String(p.text ?? '').trim();
      if (!text) throw bad('text');
      return job(m, b, `About the thread “${about.shell.title || 'Untitled thread'}” (thread_id ${about.shell.id}):\n\n${text}`, 'mention', about, undefined, false, p.aside ? String(p.aside) : undefined);
    }
    case 'bot.fresh': {
      const b = find(m, p.id);
      const old = m.threads.get(b.threadId);
      if (old && old.shell.run === 'working') throw new EngineError('conflict', 'working');
      b.earlier = [b.threadId, ...(b.earlier ?? [])].slice(0, 20);
      b.threadId = uid('t');
      conversation(m, b);
      m.emit('bot', { bot: view(m, b) });
      return { bot: view(m, b) };
    }
    case 'bot.search': {
      const words = String(p.query ?? '').toLowerCase().split(/\s+/).filter(Boolean);
      if (p.id) find(m, p.id);
      if (!words.length) return { hits: [] };
      const hits: P.BotSearchHit[] = [];
      for (const b of st.list.filter((x) => !p.id || x.id === p.id))
        for (const tid of [b.threadId, ...(b.earlier ?? [])])
          for (const e of m.threads.get(tid)?.entries ?? []) {
            const text = e.type === 'user' || e.type === 'agent' ? e.text : '';
            const low = text.toLowerCase();
            if (text && words.every((w) => low.includes(w))) {
              const i = low.indexOf(words[0]);
              hits.push({ botId: b.id, threadId: tid, entryId: e.id, at: e.at, snippet: (i > 60 ? '…' : '') + text.slice(Math.max(0, i - 60), i + 100).replace(/\s+/g, ' ') });
            }
          }
      const lumi = st.list.find((b) => b.lumi);
      if (lumi && (!p.id || p.id === lumi.id) && words.every((w) => 'the relay tests take about four minutes on build-box.'.includes(w)))
        hits.push({ botId: lumi.id, file: 'notes/relay.md', at: m.now() - 3 * 24 * H, snippet: 'The relay tests take about four minutes on build-box.' });
      return { hits: hits.sort((a, b) => b.at - a.at).slice(0, Math.min(100, Number(p.limit) || 30)) };
    }
    case 'bot.secret': {
      const b = find(m, p.id);
      if (!b.secret || b.secret.id !== p.askId) throw new EngineError('not-found', 'not asking');
      const name = b.secret.name;
      delete b.secret;
      const t = m.threads.get(b.threadId);
      if (t) {
        m.entry(t, { type: 'notice', id: uid('n'), at: m.now(), notice: 'bot-watch', bot: { botId: b.id, kind: 'secret', title: name, ...(p.value ? { text: 'saved' } : {}) } });
        if (t.shell.run !== 'working' && t.shell.run !== 'waiting') {
          const words = p.value ? `Thanks. ${name} is saved where only I read it; I'll use it now.` : `I'll go on without ${name}.`;
          m.entry(t, { type: 'agent', id: uid('a'), at: m.now(), agentId: b.agentId, state: 'done', text: words, steps: [], workedMs: 1_200 });
          setLast(m, b, words, 'bot');
        }
      }
      m.emit('bot', { bot: view(m, b) });
      return {};
    }
    case 'bot.activity': {
      const b = find(m, p.id);
      const all = st.activity.get(b.id) ?? [];
      const before = typeof p.before === 'number' ? p.before : Infinity;
      const limit = Math.max(1, Math.min(500, Number(p.limit) || 100));
      const list = all.filter((a) => a.at < before).sort((x, y) => y.at - x.at);
      return { activity: list.slice(0, limit), more: list.length > limit };
    }
  }
  throw bad(method);
}
