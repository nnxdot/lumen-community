// Installing, updating and signing in agents in the MockEngine (docs/AGENTSETUP.md): agent.plan, install, update,
// signIn, input, stop, jobs and path, as the engine answers them, with jobs that print as an installer prints and
// wait as a sign-in waits. Loaded the first time one is called; a timer runs only while a job does. `?setup=` in the
// page's address sets how they go, for the checks and the pictures: `fail` (an installer that fails), `slow` (one
// that waits for Stop), `long` (worst-case output), `signedout` (Cursor's sign-in stopped working 40 minutes ago),
// `nonode` (no Node.js on the computer), `fresh` (Claude Code and Codex not installed yet), `claudeout` and `codexout`
// (signed out); several at once with commas (`?setup=fresh,fail`). r16-devin: `nodevin` (Devin not installed).
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { World } from './world';

interface Inside {
  w: World;
  opts: { client: boolean; speed: number };
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  later(fn: () => void, ms: number): unknown;
}

/** r11-more: another instance (`claude~work`) installs and signs in as its agent. */
const B = (id: string) => id.split('~')[0];
const NAMES: Record<string, string> = { claude: 'Claude Code', codex: 'Codex', cursor: 'Cursor', opencode: 'OpenCode', antigravity: 'Antigravity', muse: 'Muse', devin: 'Devin', pi: 'Pi' };
const SITES: Record<string, string> = {
  claude: 'https://code.claude.com/docs',
  codex: 'https://developers.openai.com/codex',
  cursor: 'https://cursor.com/cli',
  opencode: 'https://opencode.ai',
  antigravity: 'https://antigravity.google',
  muse: 'https://dev.meta.ai',
  devin: 'https://docs.devin.ai/cli',
  pi: 'https://pi.dev',
};
const PROGRAM: Record<string, string> = { claude: 'claude', codex: 'codex', cursor: 'cursor-agent', opencode: 'opencode', antigravity: 'agy', muse: 'muse', devin: 'devin', pi: 'pi' };

const flags = () => (typeof location !== 'undefined' ? (new URLSearchParams(location.search).get('setup') ?? '').split(',') : []);
/** The one of `fail`, `slow` and `long` the page asked for. */
const flag = () => flags().find((f) => f === 'fail' || f === 'slow' || f === 'long') ?? null;
const has = (f: string) => flags().includes(f);

interface Run {
  job: P.AgentJob;
  timers: unknown[];
  waits?: (text: string) => void;
}
type Inner = World & { setupJobs?: Run[]; setupChosen?: Record<string, string>; setupBegun?: boolean };
const jobs = (w: World) => ((w as Inner).setupJobs ??= []);

/** At the first call: the page's `?setup=signedout`. */
export function begin(m: Inside) {
  const w = m.w as Inner;
  if (w.setupBegun) return;
  w.setupBegun = true;
  const at = (id: string) => m.w.agents.find((a) => a.id === id);
  if (has('signedout') && at('cursor')) {
    at('cursor')!.signedOutAt = Date.now() - 40 * 60_000;
    at('cursor')!.problem = 'not-signed-in';
  }
  if (has('fresh'))
    for (const id of ['claude', 'codex']) {
      const a = at(id);
      if (a) Object.assign(a, { installed: false, version: undefined, problem: undefined });
    }
  if (has('claudeout') && at('claude')) Object.assign(at('claude')!, { problem: 'not-signed-in', signIn: 'claude /login' });
  if (has('codexout') && at('codex')) Object.assign(at('codex')!, { problem: 'not-signed-in', signIn: 'codex login' });
  const devin = has('nodevin') ? at('devin') : undefined;
  if (devin) Object.assign(devin, { installed: false, version: undefined, problem: undefined, models: [], plan: undefined, apiKey: undefined });
  // Only when the page asked for a change: a page that set its own agents keeps them.
  if (['signedout', 'fresh', 'claudeout', 'codexout', 'nodevin'].some(has)) m.emit('agents', { agents: m.w.agents });
}

function os(m: Inside): 'mac' | 'windows' | 'linux' {
  return m.w.machines.find((x) => x.self)?.os ?? 'mac';
}
function machine(m: Inside) {
  return m.w.machines.find((x) => x.self)?.name ?? 'this computer';
}

function install(m: Inside, id: string): P.AgentWay | string {
  const n = NAMES[B(id)] ?? id;
  const where = machine(m);
  if (has('nonode') && (id === 'codex' || (id === 'opencode' && os(m) === 'windows')))
    return `${n} installs with npm, which comes with Node.js, and Node.js isn't on ${where}. Install Node.js from nodejs.org, then try again.`;
  const win = os(m) === 'windows';
  const line: Record<string, string | null> = win
    ? { claude: 'irm https://claude.ai/install.ps1 | iex', codex: 'npm install -g @openai/codex', cursor: "irm 'https://cursor.com/install?win32=true' | iex", opencode: 'npm install -g opencode-ai', antigravity: null, muse: null, devin: 'irm https://static.devin.ai/cli/setup.ps1 | iex', pi: 'irm https://pi.dev/install.ps1 | iex' }
    : {
        claude: 'curl -fsSL https://claude.ai/install.sh | bash',
        codex: os(m) === 'mac' ? 'brew install --cask codex' : 'npm install -g --prefix ~/.npm-global @openai/codex',
        cursor: 'curl https://cursor.com/install -fsS | bash',
        opencode: 'curl -fsSL https://opencode.ai/v2/install | bash',
        antigravity: 'curl -fsSL https://antigravity.google/cli/install.sh | bash',
        muse: 'curl -fsSL https://dev.meta.ai/install.sh | bash',
        devin: 'curl -fsSL https://cli.devin.ai/install.sh | bash',
        pi: 'curl -fsSL https://pi.dev/install.sh | sh',
      };
  const l = line[id];
  if (!l) return `${n} isn't installed from Lumen on Windows: install it from its own page, then Check again.`;
  return { id: l.startsWith('npm') ? 'npm' : l.startsWith('brew') ? 'brew' : 'script', label: `${n}'s own installer`, commands: [l] };
}

function update(id: string): P.AgentWay {
  const n = NAMES[B(id)] ?? id;
  const own: Record<string, string> = { claude: 'claude update', codex: 'brew upgrade --cask codex', cursor: 'cursor-agent update', opencode: 'opencode upgrade', antigravity: 'curl -fsSL https://antigravity.google/cli/install.sh | bash', muse: 'curl -fsSL https://dev.meta.ai/install.sh | bash', devin: 'devin update', pi: 'pi update' };
  return { id: 'own', label: `${n}'s own updater`, commands: [own[B(id)] ?? `${id} update`] };
}

function signIn(m: Inside, id: string): P.AgentWay[] | string {
  const where = machine(m);
  const here = !m.opts.client;
  switch (B(id)) {
    case 'claude':
      return [
        { id: 'plan', label: 'Your Claude plan', detail: 'Pro or Max, with your Claude account.', commands: ['claude auth login --claudeai'] },
        { id: 'console', label: 'An Anthropic Console account', detail: 'Billed by use, to that account.', commands: ['claude auth login --console'] },
      ];
    case 'codex':
      return [here ? { id: 'plan', label: 'Your ChatGPT plan', detail: 'Your browser opens on this computer.', commands: ['codex login'] } : { id: 'plan', label: 'Your ChatGPT plan', detail: "With a code. Device code sign-in must be on in ChatGPT's security settings.", commands: ['codex login --device-auth'] }];
    case 'cursor':
      return [{ id: 'plan', label: 'Your Cursor account', detail: 'Your Cursor plan.', commands: ['cursor-agent login'] }];
    case 'muse':
      return [{ id: 'plan', label: 'Your Meta account', detail: 'Your Muse plan, with a code.', commands: ['muse login'] }];
    case 'devin':
      return [here ? { id: 'plan', label: 'Your Devin account', detail: 'Your browser opens on this computer.', commands: ['devin auth login'] } : { id: 'plan', label: 'Your Devin account', detail: 'With a token from its page, pasted here.', commands: ['devin auth login --force-manual-token-flow'] }];
    case 'pi':
      return `Pi signs in to each provider on its own: run pi auth login and choose one, or set its key in Pi's environment values, on ${where}, then Check again.`;
    case 'opencode':
      return `OpenCode signs in through its own list of providers, which needs its own screen: run opencode auth login in a terminal on ${where}, then Check again.`;
    case 'antigravity':
      return `Antigravity signs in inside its own screen: run agy in a terminal on ${where} and follow it, then Check again.`;
  }
  return 'It signs in its own way: see its page, then Check again.';
}

const BREW_DEVIN: P.AgentWay = { id: 'brew', label: 'Devin from Homebrew', commands: ['brew install --cask devin-cli'] };
/** Where the engine looks on each system, as a demo computer's search path and Lumen's own places give it. */
const LOOKED: Record<'mac' | 'windows' | 'linux', string[]> = {
  mac: ['/usr/bin', '/bin', '/usr/sbin', '/sbin', '~/.claude/local', '~/.local/bin', '~/.npm-global/bin', '~/.bun/bin', '~/.volta/bin', '~/.opencode/bin', '~/.local/share/devin/cli/_versions/current/bin', '/opt/homebrew/bin', '/usr/local/bin'],
  windows: ['C:\\Windows\\system32', 'C:\\Windows', '~\\.local\\bin', '~\\AppData\\Roaming\\npm', '~\\AppData\\Local\\cursor-agent', '~\\AppData\\Local\\agy\\bin', '~\\AppData\\Local\\Microsoft\\WinGet\\Links', '~\\AppData\\Local\\devin\\cli\\bin'],
  linux: ['/usr/local/bin', '/usr/bin', '/bin', '~/.local/bin', '~/.npm-global/bin', '~/.opencode/bin', '~/.local/share/devin/cli/_versions/current/bin'],
};

function plan(m: Inside, id: string): P.AgentPlan {
  const a = m.w.agents.find((x) => x.id === id);
  // AGENTS-29: an ACP agent (the engine gives uv to one started with uvx; the demo's start their own way).
  if (a && id.startsWith('acp:'))
    return {
      agentId: id,
      machine: machine(m),
      ...(a.installed ? {} : { installNote: `${a.name} starts with its own command, which isn't on ${machine(m)}. Install it its own way, then Check again.` }),
      signInNote: `${a.name} signs in its own way: see its page, then Check again.`,
      site: 'https://agentclientprotocol.com',
    };
  if (!a || !(B(id) in NAMES)) throw new EngineError('bad-request', `${id} is not an agent Lumen installs or signs in`);
  const chosen = ((m.w as Inner).setupChosen ??= {})[id];
  const ins = a.installed ? undefined : install(m, id);
  const si = signIn(m, id);
  const home = os(m) === 'windows' ? '~\\.local\\bin\\' : '~/.local/bin/';
  // r16-devin: Devin's cask on a Mac (the demo's has Homebrew); where Lumen looked while it is not found.
  const ways = typeof ins === 'object' && B(id) === 'devin' && os(m) === 'mac' ? [ins, BREW_DEVIN] : [];
  return {
    ...(ways.length ? { installWays: ways } : {}),
    ...(a.installed || chosen ? {} : { lookedFor: [PROGRAM[B(id)]], lookedIn: LOOKED[os(m)] }),
    agentId: id,
    machine: machine(m),
    ...(typeof ins === 'object' ? { install: ins } : typeof ins === 'string' ? { installNote: ins } : {}),
    ...(a.installed ? { update: update(id) } : {}),
    ...(typeof si === 'string' ? { signInNote: si } : { signIn: si }),
    site: SITES[B(id)],
    ...(a.installed ? { foundAt: chosen ?? `${home}${PROGRAM[B(id)]}` } : {}),
    ...(chosen ? { chosen } : {}),
  };
}

function send(m: Inside, r: Run) {
  m.emit('agent.job', { job: structuredClone(r.job) });
}

/** The lines an installer prints, as the real ones print them. */
function installLines(id: string, worst: boolean): string[] {
  const n = NAMES[B(id)];
  const v = id === 'codex' ? '0.56.1' : '2.1.40';
  const base = id === 'codex'
    ? ['==> Downloading https://github.com/openai/codex/releases/download/rust-v0.56.1/codex-aarch64-apple-darwin.tar.gz', '==> Installing Cask codex', '==> Linking Binary \'codex-aarch64-apple-darwin\' to \'/opt/homebrew/bin/codex\'', 'codex was successfully installed!']
    : [`Setting up ${n}...`, `Downloading ${v} for darwin-arm64`, 'Verifying checksum', `Installing ${n} native build ${v}`, `${n} successfully installed!`, '  Location: ~/.local/bin/' + PROGRAM[B(id)]];
  if (!worst) return base;
  const many = Array.from({ length: 60 }, (_, i) => `[${String(i + 1).padStart(3, ' ')}/240] Unpacking node_modules/@anthropic-ai/claude-code/vendor/ripgrep/arm64-darwin/very/deep/folder/that/goes/on/and/on/rg-${i}.node`);
  return [...base.slice(0, 2), ...many, ...base.slice(2)];
}

function step(title: string, command?: string): P.AgentJobStep {
  return { id: '', title, ...(command ? { command } : {}), state: 'waiting' };
}

function newJob(m: Inside, kind: P.AgentJobKind, id: string, way: P.AgentWay): Run {
  const n = NAMES[B(id)];
  const steps = way.commands.map((c, i) => ({ ...step(kind === 'signIn' ? `Sign in to ${n} with ${way.label.replace(/^Your /, 'your ')}` : kind === 'update' ? `Update ${n}` : `Download and run ${n}'s installer`, c), id: `s${i + 1}` }));
  steps.push({ ...step(kind === 'signIn' ? `See that ${n} is signed in` : `Look for ${n}`), id: 'look' });
  const a = m.w.agents.find((x) => x.id === id);
  const job: P.AgentJob = {
    id: `aj-${Math.random().toString(36).slice(2, 10)}`,
    agentId: id,
    kind,
    state: 'working',
    startedAt: Date.now(),
    steps,
    ...(kind === 'signIn' ? { way: way.id } : {}),
    ...(kind === 'update' && a?.version ? { before: a.version } : {}),
  };
  const r: Run = { job, timers: [] };
  const list = jobs(m.w);
  list.push(r);
  if (list.length > 12) list.shift();
  return r;
}

function end(m: Inside, r: Run, state: P.AgentJobState, words: string) {
  r.job.state = state;
  r.job.endedAt = Date.now();
  r.job.words = words;
  delete r.job.asks;
  for (const s of r.job.steps) {
    if (s.state === 'waiting') s.state = 'skipped';
    else if (s.state === 'working') s.state = state === 'done' ? 'done' : 'failed';
  }
  r.waits = undefined;
  send(m, r);
}

/** Lines, one at a time, then `then`. */
function print(m: Inside, r: Run, lines: string[], every: number, then: () => void) {
  const t = (ms: number) => ms * (m.opts.speed || 1);
  let i = 0;
  const next = () => {
    if (r.job.state !== 'working') return;
    if (i >= lines.length) return then();
    const s = r.job.steps[0];
    (s.output ??= []).push(lines[i++]);
    if (s.output.length > 200) s.output.splice(0, s.output.length - 200);
    send(m, r);
    r.timers.push(m.later(next, t(every)));
  };
  r.timers.push(m.later(next, t(every)));
}

function found(m: Inside, r: Run, words: string, after?: string) {
  const s = r.job.steps[r.job.steps.length - 1];
  const a = m.w.agents.find((x) => x.id === r.job.agentId);
  s.state = 'done';
  s.output = [`Found at ~/.local/bin/${PROGRAM[B(r.job.agentId)]}`];
  if (after) r.job.after = after;
  if (a) {
    a.installed = true;
    if (after) a.version = after;
    if (r.job.kind === 'install' && r.job.agentId !== 'codex') {
      a.problem = 'not-signed-in';
      a.signIn = ({ claude: 'claude /login', codex: 'codex login', cursor: 'cursor-agent login', opencode: 'opencode auth login', antigravity: 'agy', muse: 'muse login', devin: 'devin auth login', pi: 'pi auth login' } as Record<string, string>)[B(r.job.agentId)];
    }
    if (a.problem === 'too-old' && r.job.kind === 'update') delete a.problem;
    m.emit('agents', { agents: m.w.agents });
  }
  end(m, r, 'done', words);
}

function signedIn(m: Inside, r: Run) {
  const a = m.w.agents.find((x) => x.id === r.job.agentId);
  if (a) {
    delete a.problem;
    delete a.signIn;
    delete a.signedOutAt;
    m.emit('agents', { agents: m.w.agents });
  }
  const s = r.job.steps[r.job.steps.length - 1];
  s.state = 'done';
  s.output = [`${NAMES[B(r.job.agentId)]} is signed in.`];
  end(m, r, 'done', `Signed in to ${NAMES[B(r.job.agentId)]} on ${machine(m)}.`);
}

export function handle(m: Inside, method: P.Method, p: Record<string, unknown>): unknown {
  begin(m);
  const t = (ms: number) => ms * (m.opts.speed || 1);
  const id = p.agentId as string;
  const running = (agent: string) => jobs(m.w).some((r) => r.job.agentId === agent && r.job.state === 'working');
  switch (method) {
    case 'agent.plan':
      return plan(m, id);
    // r22-updates: each agent's update by itself between turns, and a look for the newest versions now.
    case 'agent.autoUpdate': {
      const a = m.w.agents.find((x) => x.id === (p.id as string));
      if (!a) throw new EngineError('not-found', `no agent ${p.id as string}`);
      if (p.on) delete a.autoUpdate;
      else a.autoUpdate = false;
      m.emit('agents', { agents: m.w.agents });
      return {};
    }
    case 'agent.checkLatest':
      m.emit('agents', { agents: m.w.agents });
      return {};
    case 'agent.jobs':
      return { jobs: jobs(m.w).map((r) => structuredClone(r.job)) };
    case 'agent.path': {
      if (m.opts.client) throw new EngineError('unauthorized', 'only the computer itself may do that');
      const a = m.w.agents.find((x) => x.id === id);
      if (!a) throw new EngineError('not-found', id);
      const path = p.path as string | null;
      const chosen = ((m.w as Inner).setupChosen ??= {});
      if (path === null || !path.trim()) delete chosen[id];
      else {
        if (!/^(\/|[A-Za-z]:\\|~)/.test(path.trim())) throw new EngineError('bad-request', "the path must be the program's full path");
        if (/missing|nothing/.test(path)) throw new EngineError('not-found', `there is no program at ${path} that this computer can run`);
        chosen[id] = path.trim();
        a.installed = true;
        a.version ??= '1.0.0';
        m.emit('agents', { agents: m.w.agents });
      }
      return plan(m, id);
    }
    case 'agent.install':
    case 'agent.update': {
      const kind = method === 'agent.install' ? 'install' : 'update';
      const a = m.w.agents.find((x) => x.id === id);
      if (!a || !(B(id) in NAMES)) throw new EngineError('bad-request', id);
      if (running(id)) throw new EngineError('conflict', `${NAMES[B(id)]} is being installed or signed in already`);
      if (kind === 'install' && a.installed) throw new EngineError('conflict', `${NAMES[B(id)]} is installed already`);
      const asked = p.way as string | undefined;
      const way = kind === 'install' ? (asked === 'brew' && B(id) === 'devin' && os(m) === 'mac' ? BREW_DEVIN : install(m, id)) : update(id);
      if (typeof way === 'string') throw new EngineError('unavailable', way);
      const r = newJob(m, kind, id, way);
      r.job.steps[0].state = 'working';
      const f = flag();
      const target = a.latest ?? '2.1.41';
      const lines = kind === 'update' ? [`Current version: ${a.version ?? '2.1.40'}`, 'Checking for updates...', `Successfully updated from ${a.version ?? '2.1.40'} to version ${target}`] : installLines(id, f === 'long');
      if (f === 'fail' && kind === 'install') {
        print(m, r, lines.slice(0, 3).concat(['Checksum verification failed for claude-2.1.40-darwin-arm64.tar.gz', 'Expected 4f1c…, got 9a07…']), 260, () => {
          r.job.steps[0].state = 'failed';
          r.job.steps[0].exitCode = 1;
          end(m, r, 'failed', 'The installer stopped with an error (exit code 1). Nothing was left behind.');
        });
      } else if (f === 'slow' && kind === 'install') {
        print(m, r, lines.slice(0, 3), 260, () => undefined);
      } else
        print(m, r, lines, f === 'long' ? 40 : 260, () => {
          r.job.steps[0].state = 'done';
          r.job.steps[0].exitCode = 0;
          r.job.steps[1].state = 'working';
          send(m, r);
          r.timers.push(
            m.later(() => {
              if (kind === 'update') {
                const before = a.version ?? '2.1.40';
                found(m, r, `Updated ${NAMES[B(id)]} from ${before} to ${target}.`, target);
              } else found(m, r, `${NAMES[B(id)]} ${id === 'codex' ? '0.56.1' : '2.1.40'} is installed on ${machine(m)}.`, id === 'codex' ? '0.56.1' : '2.1.40');
            }, t(400)),
          );
        });
      send(m, r);
      return { job: structuredClone(r.job) };
    }
    case 'agent.signIn': {
      const a = m.w.agents.find((x) => x.id === id);
      if (!a?.installed) throw new EngineError('conflict', `${NAMES[B(id)] ?? id} isn't installed`);
      if (running(id)) throw new EngineError('conflict', `${NAMES[B(id)]} is being installed or signed in already`);
      const ways = signIn(m, id);
      if (typeof ways === 'string') throw new EngineError('unavailable', ways);
      const way = ways.find((w) => w.id === (p.way ?? ways[0].id)) ?? ways[0];
      const r = newJob(m, 'signIn', id, way);
      r.job.steps[0].state = 'working';
      const s = r.job.steps[0];
      if (B(id) === 'claude') {
        r.job.link = 'https://claude.ai/oauth/authorize?code=true&client_id=9d1c250a-e61b-44d9-88ed-5944d1962f5e&response_type=code&scope=user%3Ainference';
        s.output = ['Opening the sign-in page in your browser...', `If it didn't open, visit: ${r.job.link}`, 'Paste code here if prompted >'];
        r.job.asks = 'Paste code here if prompted';
        r.waits = (text) => {
          s.output!.splice(s.output!.length - 1, 1, 'Paste code here if prompted > ••••');
          if (text.trim().length < 6) {
            s.output!.push('OAuth error: Invalid code');
            s.state = 'failed';
            s.exitCode = 1;
            return end(m, r, 'failed', 'The sign-in stopped with an error (exit code 1).');
          }
          s.output!.push('Login successful.');
          s.state = 'done';
          s.exitCode = 0;
          signedIn(m, r);
        };
      } else {
        r.job.link = id === 'codex' ? 'https://auth.openai.com/codex/device' : id === 'muse' ? 'https://dev.meta.ai/device' : 'https://cursor.com/loginDeepControl?challenge=Qm2fX0e1&uuid=5f0c2d8a-1b7e-4a51-9e1c-3e0d2c7b9a41&mode=login';
        // At the computer Codex opens the browser itself and gives no code; from a device, a device code.
        if (id === 'muse' || (id === 'codex' && m.opts.client)) r.job.code = id === 'codex' ? 'WDJB-MJHT' : 'KQ7N-24RD';
        s.output = id === 'cursor' || !r.job.code
          ? [`Open the following link to sign in to ${NAMES[B(id)]}:`, r.job.link, 'Waiting for sign-in to complete...']
          : ['Follow these steps to sign in:', '1. Open this link in your browser and sign in to your account', `   ${r.job.link}`, '2. Enter this one-time code (expires in 15 minutes)', `   ${r.job.code}`];
        // As if finished in the browser a moment later, unless the page asked it to wait.
        if (flag() !== 'slow')
          r.timers.push(
            m.later(() => {
              if (r.job.state !== 'working') return;
              s.output!.push(id === 'cursor' ? '✓ Signed in as sam@example.invalid' : 'Successfully logged in');
              s.state = 'done';
              s.exitCode = 0;
              signedIn(m, r);
            }, t(4200)),
          );
      }
      send(m, r);
      return { job: structuredClone(r.job) };
    }
    case 'agent.input': {
      const r = jobs(m.w).find((x) => x.job.id === p.id);
      if (!r) throw new EngineError('not-found', 'no such sign-in');
      if (!r.waits || r.job.state !== 'working') throw new EngineError('conflict', 'this sign-in is not waiting for anything typed');
      const text = String(p.text ?? '');
      if (/[\r\n]/.test(text) || text.length > 2000) throw new EngineError('bad-request', 'one line, at most 2,000 characters');
      delete r.job.asks;
      send(m, r);
      const w = r.waits;
      r.timers.push(m.later(() => w(text), t(500)));
      return {};
    }
    case 'agent.stop': {
      const r = jobs(m.w).find((x) => x.job.id === p.id);
      if (!r) throw new EngineError('not-found', 'no such job');
      if (r.job.state === 'working') end(m, r, 'stopped', r.job.kind === 'install' ? 'Stopped. Nothing was left behind.' : 'Stopped.');
      return {};
    }
  }
  throw new EngineError('bad-request', method);
}
