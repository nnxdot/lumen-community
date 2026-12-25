// r27-computer (item 76, COMPUTER.md) in the MockEngine: using this computer, as computer.rs keeps it, in memory.
// Scenes by `?computer=`: `off` (the default: off on this computer), `on`, `perms` (on, Screen Recording not yet given),
// `live` (on, the first working thread's agent uses Safari), `ask` (on, the first thread asks to use Safari), `more`
// (the ask is for more than Plan), `worst` (long names, many apps, a long step list); r28: `linux`, `terminal`; r29
// (item 128): `done` (a finished thread's use has ended: its card's done state), `doneworst` (the same, long names).
// Nothing is seen or clicked.
import * as P from '../../protocol/types';
import type { MockThread } from './world';

interface Inside {
  threads: Map<string, MockThread>;
  readonly machineName: string;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
}

const scene = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('computer') ?? 'off' : 'off';
const NEVER: P.NeverApp[] = [
  { name: 'Passwords', bundleId: 'com.apple.Passwords' },
  { name: 'Keychain Access', bundleId: 'com.apple.keychainaccess' },
  { name: '1Password', bundleId: 'com.1password.1password' },
];
// A 4 by 3 grey picture of a window, for the live card.
const SHOT = 'data:image/svg+xml;base64,' + (typeof btoa !== 'undefined' ? btoa('<svg xmlns="http://www.w3.org/2000/svg" width="480" height="300"><rect width="480" height="300" fill="#f4f3f1"/><rect width="480" height="28" fill="#e6e4e1"/><circle cx="16" cy="14" r="5" fill="#cfccc6"/><circle cx="32" cy="14" r="5" fill="#cfccc6"/><circle cx="48" cy="14" r="5" fill="#cfccc6"/><rect x="150" y="7" width="180" height="14" rx="4" fill="#fff"/><text x="240" y="100" font-family="sans-serif" font-size="18" font-weight="700" text-anchor="middle" fill="#222">Sign in</text><rect x="150" y="120" width="180" height="26" rx="5" fill="#fff" stroke="#d4d1cb"/><rect x="150" y="154" width="180" height="26" rx="5" fill="#fff" stroke="#d4d1cb"/><rect x="150" y="192" width="180" height="28" rx="5" fill="#1f2a44"/></svg>') : '');

let st: P.ComputerState | null = null;

function first(m: Inside): MockThread | undefined {
  const all = [...m.threads.values()].filter((t) => !t.shell.sideOf);
  return all.find((t) => t.shell.run === 'working') ?? all[0];
}

const lastAgent = (t: MockThread) => t.entries.findLast((e) => e.type === 'agent')?.id;

/** r29-computer: a use that has ended, as the engine keeps it for its card (under the reply it stood in). */
function ended(l: P.ComputerLive, t: MockThread | undefined, now = Date.now()): P.ComputerLive {
  const entryId = l.entryId ?? (t ? lastAgent(t) : undefined);
  return { ...l, ...(entryId ? { entryId } : {}), endedAt: now, steps: l.steps.map((x) => (x.state === 'now' ? { ...x, state: 'done' } : x)) };
}

function make(m: Inside): P.ComputerState {
  const worst = scene === 'worst';
  const on = scene !== 'off';
  const s: P.ComputerState = {
    use: {
      on,
      never: worst ? [...NEVER, { name: 'A very long app name that keeps going past the edge of its chip' }, { name: 'Bitwarden' }, { name: 'Banking' }, { name: 'Messages' }] : NEVER,
      ...(worst ? { level: 'acceptEdits' as const, alwaysAsk: true, alwaysApps: ['Safari', 'Xcode', 'Simulator', 'System Settings'] } : {}),
    },
    // r28-computer (item 117): `linux` (GNOME on Wayland: nothing asked for, the driver's limit said), `terminal` (the
    // engine started from Terminal, so the Mac asks for Terminal; neither permission given yet).
    perms:
      scene === 'linux'
        ? { accessibility: 'notNeeded', screen: 'notNeeded' }
        : scene === 'terminal'
          ? { accessibility: 'notYet', screen: 'notYet', asksAs: 'Terminal' }
          : { accessibility: 'allowed', screen: scene === 'perms' || worst ? 'notYet' : 'allowed', asksAs: 'Lumen' },
    driver: { present: true, version: '0.73.4', running: scene === 'live' || scene === 'worst', ...(scene === 'linux' ? { limit: 'waylandGnome' as const } : {}) },
  };
  const t = first(m);
  if (t && (scene === 'live' || worst)) {
    const now = Date.now();
    const steps: P.ComputerStep[] = worst
      ? Array.from({ length: 8 }, (_, i) => ({ text: i === 7 ? 'Clicked “Continue with a much longer button label than any app should have”' : `Step ${i + 1}: typed into “Field ${i + 1}”`, state: i === 7 ? 'now' : 'done', at: now - (8 - i) * 4000 }))
      : [
          { text: 'Opened localhost:5173/sign-in', state: 'done', at: now - 30000 },
          { text: 'Typed the test email into “Email”', state: 'done', at: now - 12000 },
          { text: 'Pressing “Sign in”', state: 'now', at: now - 2000 },
        ];
    s.live = [{ threadId: t.shell.id, agentId: t.shell.agentId, who: worst ? 'An agent with a very long name indeed' : 'Claude Code', app: worst ? 'A very long app name that keeps going' : 'Safari', level: t.shell.access, startedAt: now - 42000, steps, picture: SHOT, bounds: { x: 100, y: 80, width: 900, height: 600 } }];
  }
  if (scene === 'done' || scene === 'doneworst') {
    const d = [...m.threads.values()].find((x) => !x.shell.sideOf && x.shell.run !== 'working' && lastAgent(x));
    const now = Date.now();
    const long = scene === 'doneworst';
    if (d)
      s.done = [
        ended(
          {
            threadId: d.shell.id,
            agentId: d.shell.agentId,
            who: long ? 'An agent with a very long name indeed' : 'Claude Code',
            app: long ? 'A very long app name that keeps going past the edge of the card' : 'Safari',
            level: d.shell.access,
            startedAt: now - 83000,
            steps: [
              { text: 'Opened localhost:5173/sign-in', state: 'done', at: now - 70000 },
              { text: long ? 'Typed into “A field with a label much longer than any app should give one”' : 'Typed the test email into “Email”', state: 'done', at: now - 40000 },
              { text: 'Pressed “Sign in”', state: 'done', at: now - 3000 },
            ],
            picture: SHOT,
          },
          d,
          now,
        ),
      ];
  }
  if (t && (scene === 'ask' || scene === 'more')) {
    const pd: P.RequestPending = {
      type: 'request',
      id: 'cupd-1',
      threadId: t.shell.id,
      at: Date.now(),
      tool: 'computer',
      title: 'Use Safari',
      reason: "Open localhost:5173/sign-in, fill in the test account's email and press Sign in.",
      scopes: ['once', 'thread', 'computer'],
      computer: { app: 'Safari', computer: m.machineName || 'this computer', level: scene === 'more' ? 'plan' : 'acceptEdits', more: scene === 'more', why: "Open localhost:5173/sign-in, fill in the test account's email and press Sign in." },
    };
    if (!t.pending.some((x) => x.type === 'request' && x.id === pd.id)) {
      t.pending.push(pd);
      t.shell = { ...t.shell, run: 'waiting', attention: { kind: 'request', at: Date.now(), pendingId: pd.id, tool: 'computer', detail: `Safari on ${m.machineName || 'this computer'}` } };
      m.emit('pending', { threadId: t.shell.id, pending: pd });
      m.emit('shell', { thread: t.shell });
    }
  }
  return s;
}

function emit(m: Inside) {
  if (st) m.emit('computer', { computer: st });
}

export function handle(m: Inside, method: P.Method, p: Record<string, unknown>): unknown {
  st ??= make(m);
  switch (method) {
    case 'computer.get':
      return st;
    case 'computer.set': {
      const q = p as P.ComputerSetParams;
      if (q.threadId || q.botId) {
        const list = (st.overrides ?? []).filter((o) => !(o.threadId === q.threadId && o.botId === q.botId));
        const level = q.level === '' ? undefined : q.level;
        if (level || q.alwaysAsk) list.push({ ...(q.threadId ? { threadId: q.threadId } : {}), ...(q.botId ? { botId: q.botId } : {}), ...(level ? { level } : {}), ...(q.alwaysAsk ? { alwaysAsk: true } : {}) });
        st = { ...st, overrides: list };
      } else {
        const u = { ...st.use };
        if (q.on !== undefined) u.on = q.on;
        if (q.level !== undefined) {
          if (q.level === '') delete u.level;
          else u.level = q.level;
        }
        if (q.alwaysAsk !== undefined) u.alwaysAsk = q.alwaysAsk;
        if (q.never) u.never = q.never;
        if (q.alwaysApps) u.alwaysApps = q.alwaysApps;
        st = { ...st, use: u, ...(u.on ? {} : { live: [] }) };
      }
      emit(m);
      return st;
    }
    case 'computer.stop': {
      // r29-computer: a use stopped ends as one whose turn ended does: its card settles into its done state.
      const gone = (st.live ?? []).filter((l) => !p.threadId || l.threadId === p.threadId);
      const done = [...(st.done ?? []).filter((d) => !gone.some((g) => g.threadId === d.threadId)), ...gone.map((l) => ended(l, m.threads.get(l.threadId)))];
      st = { ...st, live: (st.live ?? []).filter((l) => p.threadId && l.threadId !== p.threadId), done, driver: { ...st.driver, running: false } };
      emit(m);
      return {};
    }
    case 'computer.perm':
      st = { ...st, perms: { ...st.perms, [String(p.which)]: 'allowed' } };
      emit(m);
      return {};
  }
  return {};
}
