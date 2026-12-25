// Terminals in the MockEngine (PROTOCOL-2.md, "A terminal in a thread"): a stand-in shell, so the browser's demo and
// the checkers can draw a terminal without an engine. Loaded the first time a terminal method is called. It echoes
// what is typed and answers a few commands: echo, ls, pwd, clear, seq N (a flood, sent as the engine sends it: at most
// 128 KB about 30 times a second) and exit [code]. It keeps output and offsets as the engine does.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { World, MockThread } from './world';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
}

interface Fake {
  t: P.Terminal;
  kept: string;
  offset: number;
  line: string;
  attached: boolean;
  flood: ReturnType<typeof setTimeout> | null;
}

const KEEP = 256 * 1024;
const terms = new Map<string, Fake>();
let n = 0;
const enc = new TextEncoder();
const bytes = (s: string) => enc.encode(s).length;

const B = '\x1b[1m',
  G = '\x1b[32m',
  D = '\x1b[2m',
  R = '\x1b[0m';
const prompt = (f: Fake) => `${B}${f.t.cwd.split('/').pop() || '~'}${R} ${G}%${R} `;

function out(m: Inside, f: Fake, data: string) {
  f.kept += data;
  if (f.kept.length > KEEP) f.kept = f.kept.slice(f.kept.length - (KEEP * 3) / 4);
  f.offset += bytes(data);
  if (f.attached) m.emit('terminal.output', { threadId: f.t.threadId, terminalId: f.t.id, data, offset: f.offset });
}

function run(m: Inside, f: Fake, cmd: string) {
  const [name, ...args] = cmd.trim().split(/\s+/);
  const say = (s: string) => out(m, f, s.replace(/\n/g, '\r\n'));
  switch (name) {
    case '':
      break;
    case 'echo':
      say(args.join(' ') + '\n');
      break;
    case 'pwd':
      say(f.t.cwd + '\n');
      break;
    case 'ls':
      say(`${B}\x1b[34msrc${R}  ${B}\x1b[34mtests${R}  README.md  package.json  ${G}build.sh${R}\n`);
      break;
    case 'colors':
      say(Array.from({ length: 16 }, (_, i) => `\x1b[${i < 8 ? 30 + i : 82 + i}mC${i}${R}`).join(' ') + ` \x1b[38;5;250mpale${R} \x1b[38;2;255;220;0myellow${R}\n`);
      break;
    case 'clear':
      out(m, f, '\x1b[H\x1b[2J');
      break;
    case 'git':
      say(`On branch main\nChanges not staged for commit:\n\t${'\x1b[31m'}modified:   src/upload.ts${R}\n${D}no changes added to commit${R}\n`);
      break;
    case 'seq': {
      const to = Math.min(2_000_000, Math.max(1, Number(args[0]) || 1000));
      let i = 1;
      const step = () => {
        let s = '';
        while (i <= to && s.length < 128 * 1024) s += `${i++}\r\n`;
        out(m, f, s);
        if (i <= to) f.flood = setTimeout(step, 33);
        else {
          f.flood = null;
          out(m, f, prompt(f));
        }
      };
      step();
      return;
    }
    case 'exit': {
      const code = Number(args[0]) || 0;
      f.t = { ...f.t, exit: { at: Date.now(), code } };
      m.emit('terminal', { terminal: f.t });
      return;
    }
    default:
      say(`zsh: command not found: ${name}\n`);
  }
  out(m, f, prompt(f));
}

function get(id: unknown) {
  const f = terms.get(String(id));
  if (!f) throw new EngineError('not-found', 'no terminal');
  return f;
}

/** PROJECTS.md: one of a project's scripts in a terminal of its own, as the engine's project.run starts it: its
 *  command, what a dev server would print, and (for a script that is not a server) its end. */
export function script(m: Inside, p: Record<string, unknown>): { terminal: P.Terminal } {
  const tid = String(p.threadId);
  const th = m.threads.get(tid);
  if (!th) throw new EngineError('not-found', 'no thread');
  const proj = m.w.projects.find((x) => x.id === th.shell.projectId);
  const s = proj?.scripts?.find((x) => x.name.toLowerCase() === String(p.name).trim().toLowerCase());
  if (!proj || !s) throw new EngineError('not-found', `${proj?.name ?? 'The project'} has no script ${String(p.name)}`);
  const t: P.Terminal = { id: `tm-mock${++n}`, threadId: tid, shell: 'zsh', cwd: th.shell.worktree?.path ?? proj.path, cols: Number(p.cols), rows: Number(p.rows), startedAt: Date.now(), script: s.name };
  const f: Fake = { t, kept: '', offset: 0, line: '', attached: true, flood: null };
  terms.set(t.id, f);
  m.emit('terminal', { terminal: t });
  const port = th.shell.worktree?.port ?? 3000;
  const server = /dev|serve|start|watch/i.test(s.command);
  setTimeout(() => {
    out(m, f, `${D}$ ${s.command.replace(/\$PORT|\$LUMEN_PORT/g, String(port))}${R}\r\n`);
    if (server) out(m, f, `\r\n  ${G}VITE v6.0.7${R}  ready in 412 ms\r\n\r\n  ➜  Local:   http://localhost:${port}/\r\n  ➜  Network: use --host to expose\r\n`);
    else {
      out(m, f, `added 412 packages, and audited 413 packages in 3s\r\n\r\nfound ${G}0${R} vulnerabilities\r\n`);
      f.t = { ...f.t, exit: { at: Date.now(), code: 0 } };
      m.emit('terminal', { terminal: f.t });
    }
  }, 0);
  return { terminal: t };
}

export function handle(m: Inside, method: P.Method, p: Record<string, unknown>): unknown {
  switch (method) {
    case 'terminal.open': {
      const tid = String(p.threadId);
      const th = m.threads.get(tid);
      if (!th) throw new EngineError('not-found', 'no thread');
      const mine = [...terms.values()].filter((x) => x.t.threadId === tid);
      if (mine.length >= 4) {
        const old = mine.find((x) => x.t.exit);
        if (!old) throw new EngineError('conflict', 'a thread has at most 4 terminals');
        terms.delete(old.t.id);
        m.emit('terminal.gone', { threadId: tid, id: old.t.id });
      }
      const proj = m.w.projects.find((x) => x.id === th.shell.projectId);
      const t: P.Terminal = { id: `tm-mock${++n}`, threadId: tid, shell: 'zsh', cwd: th.shell.worktree?.path ?? proj?.path ?? '/Users/you', cols: Number(p.cols), rows: Number(p.rows), startedAt: Date.now() };
      const f: Fake = { t, kept: '', offset: 0, line: '', attached: true, flood: null };
      terms.set(t.id, f);
      m.emit('terminal', { terminal: t });
      // After the reply, as the engine's output follows its answer.
      setTimeout(() => out(m, f, `${D}Last login on ttys004${R}\r\n` + prompt(f)), 0);
      return { terminal: t };
    }
    case 'terminal.list':
      return { terminals: [...terms.values()].filter((x) => x.t.threadId === p.threadId).map((x) => x.t) };
    case 'terminal.attach': {
      const f = get(p.id);
      f.attached = true;
      return { terminal: f.t, data: f.kept, offset: f.offset };
    }
    case 'terminal.detach':
      if (terms.has(String(p.id))) get(p.id).attached = false;
      return {};
    case 'terminal.write': {
      const f = get(p.id);
      if (f.t.exit) throw new EngineError('conflict', 'ended');
      if (f.flood) {
        // Ctrl C stops a flood.
        if (String(p.data).includes('\x03')) {
          clearTimeout(f.flood);
          f.flood = null;
          out(m, f, '^C\r\n' + prompt(f));
        }
        return {};
      }
      // Keys a shell reads as escape sequences (the arrows) move nothing in the stand-in.
      for (const ch of String(p.data).replace(/\x1b(\[[0-9;]*[A-Za-z~]|O[A-Za-z])/g, '').replace(/[\x1b\t]/g, '')) {
        if (ch === '\r') {
          out(m, f, '\r\n');
          const line = f.line;
          f.line = '';
          run(m, f, line);
        } else if (ch === '\x7f') {
          if (f.line) {
            f.line = f.line.slice(0, -1);
            out(m, f, '\b \b');
          }
        } else if (ch === '\x03') {
          f.line = '';
          out(m, f, '^C\r\n' + prompt(f));
        } else if (ch >= ' ') {
          f.line += ch;
          out(m, f, ch);
        }
      }
      return {};
    }
    case 'terminal.resize': {
      const f = get(p.id);
      f.t = { ...f.t, cols: Number(p.cols), rows: Number(p.rows) };
      m.emit('terminal', { terminal: f.t });
      return {};
    }
    case 'terminal.ack':
      get(p.id);
      return {};
    case 'terminal.clear':
      get(p.id).kept = '';
      return {};
    case 'terminal.close': {
      const f = get(p.id);
      if (f.flood) clearTimeout(f.flood);
      terms.delete(f.t.id);
      m.emit('terminal.gone', { threadId: f.t.threadId, id: f.t.id });
      return {};
    }
  }
  throw new EngineError('bad-request', method);
}
