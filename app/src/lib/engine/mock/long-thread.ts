// The long thread data set (`?data=long`, round 29 lane phone, Sam's 141: "the whole thread is laggy"): the demo,
// with one long OpenCode thread as hers was, "echo-fs", working for half an hour. A few hundred entries of long
// Markdown (headings, lists, tables, code), many steps and folds per reply, commands with their output, thoughts,
// and its last reply still writing with a long run of steps. The figures in docs/reports/R29-PHONE.md are taken on it.
import type * as P from '../../protocol/types';
import { demo } from './demo';
import { blankShell, type World } from './world';

const S = 1000,
  M = 60 * S;

export const LONG_ID = 't-echo';
/** Messages from her in the thread; each has a reply, so the thread has twice as many entries and a notice now and then. */
const TURNS = 160;

const FILES = ['src/echo.rs', 'src/fs/walk.rs', 'src/fs/watch.rs', 'src/server.rs', 'src/config.rs', 'tests/walk.rs', 'tests/watch.rs', 'Cargo.toml', 'README.md', 'src/fs/cache.rs'];

function code(n: number): string {
  const rows: string[] = [];
  for (let i = 0; i < 18 + (n % 14); i++) rows.push(i % 6 === 0 ? `    // step ${i}: keep the walk bounded` : `    let part_${i} = walk.next_entry(&root, depth + ${i % 4})?;`);
  return ['```rust', `pub fn walk_${n}(root: &Path, depth: usize) -> io::Result<Vec<Entry>> {`, '    let mut walk = Walker::new(root);', ...rows, '    Ok(walk.into_entries())', '}', '```'].join('\n');
}

function reply(n: number): string {
  const f = FILES[n % FILES.length];
  const parts = [
    `## Pass ${n + 1}: ${['the walker', 'the watcher', 'the cache', 'the server'][n % 4]}`,
    `I read \`${f}\` and the tests around it. The walk kept every entry it met in one vector, so a tree of **${(n % 9) + 2}0,000 files** held all of them before the first was sent. It now yields them as it goes, and the watcher only looks at the folders it was told about.`,
    '',
    '- The walk stops at the depth set in `config.rs`.',
    '- Symbolic links are followed once, then remembered.',
    `- \`${f}\` lost ${n % 30} lines and gained ${(n * 7) % 40}.`,
    '- Errors on one folder no longer end the whole walk.',
    '',
    code(n),
    '',
  ];
  if (n % 3 === 0)
    parts.push('| Case | Before | After |', '|---|---:|---:|', `| 10k files | ${200 + n} ms | ${40 + (n % 20)} ms |`, `| 100k files | ${2100 + n * 3} ms | ${380 + (n % 50)} ms |`, '| Deep tree | stack overflow | ok |', '');
  if (n % 4 === 1) parts.push('> The watch test is flaky on a slow disk, so it now waits on the event rather than a timer.', '');
  parts.push(`Next I will look at ${FILES[(n + 3) % FILES.length]}, where the same pattern shows up twice.`);
  return parts.join('\n');
}

function steps(n: number, at: number, count: number, text: string, running = false): P.Step[] {
  const textLen = text.length;
  // At the end of a paragraph, as an agent pauses there to work.
  const brk = (k: number) => {
    const j = text.indexOf('\n\n', k);
    return j < 0 ? textLen : j;
  };
  const out: P.Step[] = [];
  const kinds: P.Step['kind'][] = ['read', 'search', 'read', 'edit', 'run', 'think', 'read', 'edit'];
  for (let i = 0; i < count; i++) {
    const kind = kinds[(i + n) % kinds.length];
    const f = FILES[(i + n) % FILES.length];
    const last = running && i === count - 1;
    out.push({
      id: `s-echo-${n}-${i}`,
      kind,
      state: last ? 'running' : 'ok',
      startedAt: at + i * 4 * S,
      ...(last ? {} : { ms: kind === 'run' ? 6 * S + i * 100 : kind === 'think' ? 3 * S : 150 }),
      // Steps among the words, as OpenCode's replies keep them (Step.textAt): four at a time between its sentences,
      // each four a fold ("Ran 2 commands").
      textAt: brk(Math.round((textLen * Math.floor(i / 4)) / Math.max(1, Math.ceil(count / 4)))),
      ...(kind === 'read' ? { path: f } : {}),
      ...(kind === 'search' ? { title: `next_entry`, detail: `${i % 7} matches in ${(i % 3) + 1} files` } : {}),
      ...(kind === 'edit' ? { path: f, add: (i * 3) % 17, del: i % 5 } : {}),
      ...(kind === 'think' ? { detail: 'The walk holds every entry before it sends one.', answer: 'The walk holds every entry before it sends one.\n\nIf it yields as it goes, the first entries reach the page at once and memory stays flat.' } : {}),
      ...(kind === 'run'
        ? {
            command: i % 2 ? 'cargo test --test walk' : 'cargo clippy -- -D warnings',
            ...(last ? {} : { exitCode: 0 }),
            output: Array.from({ length: 24 }, (_, k) => (k === 23 ? 'test result: ok. 41 passed; 0 failed' : `test walk::case_${k} ... ok`)),
          }
        : {}),
    });
  }
  return out;
}

export function longWorld(now: number): World {
  const w = demo(now);
  const at = (ago: number) => now - ago;
  const entries: P.Entry[] = [];
  const t0 = at(29 * M + 23 * S);
  for (let n = 0; n < TURNS; n++) {
    const t = t0 - (TURNS - n) * 3 * M;
    entries.push({ type: 'user', id: `u-echo-${n}`, at: t, text: n % 5 === 0 ? `Keep going on echo-fs. Pass ${n + 1}: make the walk faster on a big tree and keep the tests green, then tell me what changed and why.` : `Pass ${n + 1}, go on.` });
    const text = reply(n);
    entries.push({
      type: 'agent',
      id: `a-echo-${n}`,
      at: t + 5 * S,
      agentId: 'opencode',
      model: 'opencode-go/kimi-k3',
      state: 'done',
      workedMs: 90 * S + (n % 13) * 7 * S,
      text,
      steps: steps(n, t + 6 * S, 8 + (n % 5) * 6, text),
    });
    if (n % 25 === 24) entries.push({ type: 'notice', id: `n-echo-${n}`, at: t + 2 * M, notice: 'committed' });
  }
  // The turn that works now: her message, and a reply still writing with a long run of steps behind it.
  entries.push({ type: 'user', id: 'u-echo-now', at: t0 - 10 * S, text: 'Now the watcher: it misses changes made while it starts. Find out why and fix it, with a test.' });
  const live = reply(TURNS) + '\n\nThe watcher starts its walk before it subscribes, so';
  entries.push({ type: 'agent', id: 'a-echo-now', at: t0, agentId: 'opencode', model: 'opencode-go/kimi-k3', state: 'working', text: live, steps: steps(TURNS, t0 + S, 120, live, true) });
  w.threads.unshift({
    shell: blankShell(
      LONG_ID,
      {
        agentId: 'opencode',
        machineId: w.machineId,
        projectId: 'p-lumen',
        title: 'echo-fs',
        run: 'working',
        model: 'opencode-go/kimi-k3',
        attention: { kind: 'working', at: t0, startedAt: t0 },
        updatedAt: at(5 * S),
      },
      entries[0].at,
    ),
    entries,
    pending: [],
    queue: [],
    files: [],
    allowed: new Set(),
  });
  return w;
}
