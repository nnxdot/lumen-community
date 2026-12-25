// The Files panel in the MockEngine (PROTOCOL-2.md, "The Files panel", round 9), as the engine answers it: a made-up
// project for each thread (its changed files among them), a folder at a time, folders first; text made from a file's
// name; the agents' instruction files and Markdown written back into memory, only over the version the edit began from;
// and the engine's own refusals in its own words. Nothing here touches a disk or opens anything.
// The worst data set adds long names and a folder of 50,000 files, made only for the page asked for.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { MockThread, World } from './world';

interface Inside {
  w: World;
  thread(id: string): MockThread;
}

const ROOT = '/home/dev/lumen';
const OUTSIDE = "Lumen opens only the files inside the thread's own folder.";
/** Round 16 (ghlinks): made-up paths outside the thread's folder that the demo's computer has. */
const OUTSIDE_PATHS: Record<string, 'file' | 'folder' | 'program'> = {
  'c:/users/dev/documents/repos/demo/build/operator/live/demo/demo-app.exe': 'program',
  'c:/users/dev/documents/repos/demo/build/operator/live/demo': 'folder',
  '/home/dev/notes/plan.md': 'file',
  '/home/dev/downloads': 'folder',
  '~/notes/plan.md': 'file',
};
const PAGE = 1000;
const HUGE = 50_000;

const BASE = [
  'AGENTS.md',
  'README.md',
  'package.json',
  'tsconfig.json',
  '.mcp.json',
  'src/app.ts',
  'src/store.ts',
  'src/list.ts',
  'src/row.ts',
  'src/settings.ts',
  'src/usage/UsageMeter.kt',
  'src/usage/LeftOrUsed.kt',
  'src/usage/LimitWindow.kt',
  'src/ui/Button.svelte',
  'src/ui/theme.css',
  'Server/lumen-server.py',
  'Server/test_limits.py',
  'Server/testdata/limits.json',
  'Relay/lumen_relay.py',
  'Docs/usage.md',
  'Docs/release-checklist.md',
  'Docs/pictures/logo.svg',
  'Docs/pictures/login.png',
  'scripts/build.sh',
  'out/logo.svg',
  'out/login.png',
  'assets/font.woff2',
  'logs/build.log',
];
const WORST = [
  'ドキュメント/設定/はじめに.md',
  'aleksandra/relay-retry-backoff-with-full-jitter-and-a-30s-cap-after-cloudflare-restarts/a-very-long-folder-name-that-never-ends/and-a-file-name-just-as-long-as-the-folder-it-sits-in.ts',
  'src/a-component-whose-name-is-far-too-long-to-fit-in-any-pane-without-being-cut-at-its-end.svelte',
];

/** What each thread's files hold now, once one was written (a path's text, `null` for one made and not there). */
const written = new Map<string, Map<string, string>>();

function worst(m: Inside) {
  return m.w.threads.some((t) => t.shell.title.length > 90);
}
function paths(m: Inside, t: MockThread): string[] {
  const set = new Set([...BASE, ...t.files.filter((f) => f.status !== 'deleted').map((f) => (f.status === 'renamed' && f.from ? f.path : f.path)), ...(written.get(t.shell.id)?.keys() ?? [])]);
  if (worst(m)) for (const w of WORST) set.add(w);
  return [...set];
}

function plain(rel: string): string {
  if (rel === '') return '';
  if (rel.length > 4096 || /[\0\\:]/.test(rel) || rel.startsWith('~') || rel.split('/').some((c) => !c || c === '.' || c === '..')) throw new EngineError('bad-request', OUTSIDE);
  return rel;
}

function listDir(m: Inside, t: MockThread, dir: string, from: number): P.Methods['files.list']['reply'] {
  const prefix = dir ? dir + '/' : '';
  if (worst(m) && dir === 'generated') {
    const total = HUGE;
    const entries: P.FileEntry[] = [];
    for (let i = from; i < Math.min(total, from + PAGE); i++) entries.push({ name: `part-${String(i).padStart(5, '0')}.ts`, kind: 'file', size: 120 + (i % 900) });
    return { entries, total, root: ROOT };
  }
  const folders = new Set<string>(),
    files = new Map<string, number>();
  let any = !dir;
  for (const p of paths(m, t)) {
    if (!p.startsWith(prefix)) continue;
    any = true;
    const rest = p.slice(prefix.length);
    const i = rest.indexOf('/');
    if (i >= 0) folders.add(rest.slice(0, i));
    else files.set(rest, size(t, p));
  }
  if (worst(m) && !dir) folders.add('generated');
  if (!any) {
    if (paths(m, t).includes(dir)) throw new EngineError('bad-request', 'That is a file, not a folder.');
    throw new EngineError('not-found', 'There is no such folder.');
  }
  const by = (a: string, b: string) => a.toLowerCase().localeCompare(b.toLowerCase());
  const all: P.FileEntry[] = [...[...folders].sort(by).map((name) => ({ name, kind: 'folder' as const })), ...[...files.keys()].sort(by).map((name) => ({ name, kind: 'file' as const, size: files.get(name) }))];
  return { entries: all.slice(from, from + PAGE), total: all.length, root: ROOT };
}

function size(t: MockThread, p: string) {
  if (p === 'logs/build.log') return 4_404_019;
  if (p.endsWith('.png')) return 18_230;
  if (p.endsWith('.woff2')) return 41_870;
  return textOf(t, p)?.length ?? 0;
}

const hash = (s: string) => {
  let h = 7;
  for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) % 1000003;
  return h;
};
const version = (text: string) => hash(text).toString(16).padStart(8, '0') + text.length.toString(16);

const README = `# Lumen

Lumen runs coding agents side by side on a computer, and phones steer them.

## Build

\`\`\`sh
npm ci
npm run build
\`\`\`

## Layout

- \`src/\`: the app
- \`Server/\`: the engine
- \`Relay/\`: the relay

| Part | Language | Tests |
| --- | --- | --- |
| App | TypeScript | 1,204 |
| Engine | Python | 2,049 |

![The logo](out/logo.svg)
`;
const AGENTS = `# Project instructions

## Overview
Lumen is a cross-platform ADE. Keep every screen in the app's own look.

## Commands
- Build: \`npm run build\`
- Test: \`npm test\`

## Conventions
- Plain words, sentence case.
- Never start a real agent from a test.
`;
const MCP = `{
  "mcpServers": {
    "lumen": { "command": "lumen-mcp", "args": ["--stdio"] }
  }
}
`;

function code(p: string): string {
  const name = p.slice(p.lastIndexOf('/') + 1);
  const stem = name.replace(/\.[^.]+$/, '');
  if (p.endsWith('.py'))
    return `"""${stem}: the limits each agent reports, read on a timer."""\nimport json\nfrom pathlib import Path\n\nWINDOW = 5 * 60 * 60  # five hours\n\n\nclass Limits:\n    def __init__(self, path: Path):\n        self.path = path\n        self.seen = {}\n\n    def read(self, agent: str) -> dict:\n        # The agent's own file, or nothing.\n        data = json.loads(self.path.read_text())\n        return data.get(agent, {"used": 0, "left": 100})\n`;
  if (p.endsWith('.json')) return `{\n  "name": "lumen",\n  "version": "1.0.9",\n  "private": true,\n  "scripts": { "build": "vite build", "test": "vitest run" },\n  "limits": { "window": 18000, "warnAt": 0.8 }\n}\n`;
  if (p.endsWith('.md')) return `# ${stem.replace(/[-_]/g, ' ')}\n\nThe ${stem} notes for this project.\n\n- One thing\n- Another thing\n`;
  if (p.endsWith('.sh')) return `#!/bin/sh\nset -e\n# Builds the app and the engine.\nnpm ci\nnpm run build\ncargo build --release\n`;
  if (p.endsWith('.css')) return `:root {\n  --accent: #0f6b5f;\n  --radius: 10px;\n}\n.button {\n  height: 34px;\n  padding: 0 14px;\n  border-radius: var(--radius);\n}\n`;
  if (p.endsWith('.svelte')) return `<script lang="ts">\n  // A button in the app's look.\n  let { label, onclick }: { label: string; onclick: () => void } = $props();\n</script>\n\n<button class="button" {onclick}>{label}</button>\n`;
  if (p.endsWith('.kt'))
    return `package fyi.nnx.lumen.usage\n\n/** ${stem}: how much of an agent's window is left. */\ndata class ${stem}(val used: Int, val size: Int) {\n    val left: Int get() = (size - used).coerceAtLeast(0)\n\n    fun percent(): Int = if (size == 0) 0 else left * 100 / size\n}\n`;
  const lines = [`// ${name}: part of the app.`, `import { writable } from 'svelte/store';`, '', `/** What the ${stem} keeps. */`, `export interface ${stem[0]?.toUpperCase() ?? 'X'}${stem.slice(1)}State {`, '  id: string;', '  count: number;', '  label?: string;', '}', '', `export function make${stem[0]?.toUpperCase() ?? 'X'}${stem.slice(1)}(id: string) {`, "  const s = writable({ id, count: 0, label: 'none' });", '  /* Counts once for each change. */', '  return { ...s, bump: () => s.update((v) => ({ ...v, count: v.count + 1 })) };', '}'];
  // A long file in the worst data, so the viewer has thousands of lines to draw.
  if (p.includes('a-very-long-folder')) for (let i = 0; i < 4000; i++) lines.push(`export const line${i} = ${i} * 2; // a line of a long file, number ${i}`);
  return lines.join('\n') + '\n';
}

function textOf(t: MockThread, p: string): string | null {
  const w = written.get(t.shell.id);
  if (w?.has(p)) return w.get(p)!;
  if (p === 'README.md') return README;
  if (p === 'AGENTS.md') return AGENTS;
  if (p === '.mcp.json') return MCP;
  if (p === 'CLAUDE.md') return null;
  return code(p);
}

const editable = (p: string) => p === '.mcp.json' || /\.md$/i.test(p);

export function handle(m: Inside, method: string, p: Record<string, unknown>): unknown {
  const t = m.thread(p.threadId as string);
  switch (method) {
    case 'files.list': {
      const r = listDir(m, t, plain(String(p.dir ?? '')), Number(p.from ?? 0));
      if (!p.dir)
        r.editors = [
          { id: 'vscode', name: 'Visual Studio Code' },
          { id: 'zed', name: 'Zed' },
        ];
      return r;
    }
    case 'files.read': {
      const rel = plain(String(p.path));
      if (!rel) throw new EngineError('bad-request', 'That is a folder, not a file.');
      const all = paths(m, t);
      if (!all.includes(rel) && !(worst(m) && /^generated\/part-\d{5}\.ts$/.test(rel))) {
        if (all.some((x) => x.startsWith(rel + '/'))) throw new EngineError('bad-request', 'That is a folder, not a file.');
        throw new EngineError('not-found', 'There is no such file.');
      }
      const path = `${ROOT}/${rel}`;
      if (rel === 'logs/build.log') return { kind: 'big', size: 4_404_019, version: 's4404019', path, editable: false } satisfies P.FileRead;
      if (/\.(png|woff2)$/i.test(rel)) return { kind: 'binary', size: size(t, rel), version: 'b' + hash(rel), path, editable: false } satisfies P.FileRead;
      const text = textOf(t, rel);
      if (text === null) throw new EngineError('not-found', 'There is no such file.');
      return { kind: 'text', text, size: text.length, version: version(text), path, editable: editable(rel) } satisfies P.FileRead;
    }
    case 'files.write': {
      const rel = plain(String(p.path));
      if (!editable(rel)) throw new EngineError('bad-request', 'Lumen edits only Markdown files and .mcp.json here.');
      const text = String(p.text);
      if (text.length > 1024 * 1024) throw new EngineError('bad-request', 'Lumen saves files of at most 1 MB here.');
      const now = paths(m, t).includes(rel) ? textOf(t, rel) : null;
      if (now === null && p.version) throw new EngineError('conflict', 'The file is not there any more.');
      if (now !== null && !p.version) throw new EngineError('conflict', 'There is such a file already.');
      if (now !== null && version(now) !== p.version) throw new EngineError('conflict', 'The file changed since you began editing it.');
      if (rel.includes('/') && !paths(m, t).some((x) => x.startsWith(rel.slice(0, rel.lastIndexOf('/') + 1)))) throw new EngineError('not-found', 'There is no such folder.');
      if (!written.has(t.shell.id)) written.set(t.shell.id, new Map());
      written.get(t.shell.id)!.set(rel, text);
      return { version: version(text) };
    }
    // Round 16 (ghlinks): the paths a reply names, as the engine answers: inside the thread's folder (written relative, or
    // under ROOT, or as Windows writes C:\Users\dev\lumen\…), a few made-up ones outside it (told only to the
    // computer's own app: `w.pathsDevice` makes this a device), and nothing else.
    case 'paths.check': {
      const asked = (p.paths as string[]) ?? [];
      if (asked.length > 64) throw new EngineError('bad-request', 'at most 64 paths at once');
      const all = paths(m, t);
      const device = !!(m.w as World & { pathsDevice?: boolean }).pathsDevice;
      return {
        paths: asked.map((given) => {
          const none = { path: given, kind: 'none' as const };
          const g = given.replace(/\\/g, '/');
          const rel = g.startsWith(ROOT + '/') ? g.slice(ROOT.length + 1) : /^C:\/Users\/dev\/lumen\//i.test(g) ? g.slice('C:/Users/dev/lumen/'.length) : /^([A-Za-z]:|\/|~)/.test(g) ? null : g.replace(/^\.\//, '').replace(/\/$/, '');
          if (rel !== null) {
            if (all.includes(rel)) return { path: given, kind: /\.(sh|exe|bat|cmd|ps1|command)$/i.test(rel) ? ('program' as const) : ('file' as const), rel, ...(/\.(png|woff2|jpg|pdf)$/i.test(rel) || rel === 'logs/build.log' ? {} : { text: true }) };
            if (all.some((x) => x.startsWith(rel + '/'))) return { path: given, kind: 'folder' as const, rel };
            return none;
          }
          if (device) return none;
          const away = OUTSIDE_PATHS[g.toLowerCase()];
          return away ? { path: given, kind: away, ...(away === 'file' ? { text: true } : {}) } : none;
        }),
      };
    }
    case 'paths.open': {
      if ((m.w as World & { pathsDevice?: boolean }).pathsDevice) throw new EngineError('unauthorized', "Only the computer's own app opens a path there.");
      const r = handle(m, 'paths.check', { threadId: p.threadId, paths: [p.path] }) as { paths: { kind: string }[] };
      const kind = r.paths[0].kind;
      if (kind === 'none') throw new EngineError('not-found', 'There is no such file or folder.');
      if (p.how === 'app' && kind === 'program') throw new EngineError('bad-request', "Lumen doesn't open a program with a click: it would run. Run it from its menu.");
      if (p.how === 'run' && kind !== 'program') throw new EngineError('bad-request', 'Only a program is run.');
      return {};
    }
    case 'files.open': {
      const rel = plain(String(p.path));
      if (rel && !paths(m, t).includes(rel) && !paths(m, t).some((x) => x.startsWith(rel + '/'))) throw new EngineError('not-found', 'There is no such file.');
      if (p.how === 'app' && /\.(sh|exe|command|app)$/i.test(rel)) throw new EngineError('bad-request', 'Lumen does not open a program or a script in its own app: it would run. Show it in its folder instead.');
      if (p.how === 'editor' && p.editor && !['vscode', 'zed'].includes(String(p.editor))) throw new EngineError('unavailable', 'No code editor was found on this computer.');
      return {};
    }
  }
  throw new EngineError('bad-request', method);
}
