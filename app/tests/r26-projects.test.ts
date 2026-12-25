// Round 26, lane projects (docs/reports/R26-PROJECTS.md): the folder picker's rows paint their own ground (item 9), a
// thread with no project made a project from its menu (item 26), a project moved to another computer from its menu and
// from Settings (item 25), and the files of these items carry no colour of their own.
import { describe, expect, it, vi } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { menuFor, type Act, type Entry } from '../src/lib/context/items';
import { pj } from '../src/lib/projects/open.svelte';
import { WR26P } from '../src/lib/words-r26-projects';
import type * as P from '../src/lib/protocol/types';

vi.mock('../src/lib/state/lazy.svelte', () => ({ ProjectsSheets: { get: async () => undefined }, CtxMenu: { get: async () => undefined } }));

const ROOT = path.join(__dirname, '../src/lib');
const read = (f: string) => fs.readFileSync(path.join(ROOT, f), 'utf8');
const until = async (f: () => boolean, ms = 6000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    if (vi.isFakeTimers()) await vi.advanceTimersByTimeAsync(25);
    else await new Promise((r) => setTimeout(r, 5));
  }
};
async function app(data: Parameters<typeof world>[0] = 'demo') {
  const a = new App(new MockEngine(world(data), { still: true, speed: 0 }));
  await a.connect();
  flushSync();
  return a;
}
const at = (cx: string) => ({ cx, el: {} as HTMLElement, target: {} as Element, x: 0, y: 0, touch: false, key: false, sel: '', back: null });
const acts = (es: Entry[] | undefined) => (es ?? []).filter((e): e is Act => e !== 'sep');

describe('item 9: the folder picker', () => {
  it('is the projects lane’s own, and each row paints the pop-up’s ground itself', () => {
    expect(read('projects/NewProject.svelte')).toContain("import('./FolderPick.svelte')");
    const css = read('projects/FolderPick.svelte').split('<style>')[1];
    // The Spending page's stylesheet painted every `.ti` in the app as a legend's swatch. At the merge that rule was
    // kept to the Spending page's own bars; the row still says its own colours.
    const spend = read('screens/spend/spend-r13.css');
    expect(spend).not.toMatch(/\n\.ti \{/);
    expect(spend).toMatch(/\n\.smtbar \.ti,\n\.smtl \.ti \{\n\s+background: var\(--color-m1\)/);
    const rule = css.match(/\n {2}\.ti \{([^}]*)\}/)?.[1] ?? '';
    expect(rule).toMatch(/background: transparent/);
    expect(rule).toMatch(/color: var\(--color-tx\)/);
    expect(css).toMatch(/\.ti:not\(\.on\):hover \{\s*background: var\(--color-hov\)/);
    expect(css).toMatch(/\.ti\.on \{\s*background: var\(--color-sel\)/);
    expect(css).toMatch(/\.tl \{[^}]*background: var\(--color-pop\)/);
  });
});

describe('C7: the folder picker takes a typed path, and the engine lists links to folders', () => {
  it('has a path field outside the row whose keys checks/r6link.mjs presses, and Enter opens the path, not Add', () => {
    const s = read('projects/FolderPick.svelte');
    const tp = s.match(/<div class="tp">[\s\S]*?<\/div>/)?.[0] ?? '';
    expect(tp).not.toContain('<input');
    expect(s).toMatch(/<div class="tf">\s*<input class="field mono"[^\n]*bind:value=\{typed\}[^\n]*onkeydown=\{typedKey\}/);
    expect(s).toMatch(/function typedKey[\s\S]*?e\.preventDefault\(\);[\s\S]*?go\(typed\.trim\(\)\)/);
    // A failed path is said while the list stays.
    expect(s).toMatch(/\{#if error\}<p class="dim err" role="alert">/);
    expect(WR26P.pathLabel).toBe('Folder path');
  });
  it('the engine follows a link one entry deep, and never a loop', () => {
    const rs = fs.readFileSync(path.join(__dirname, '../../crates/lumen-engine/src/set/door.rs'), 'utf8');
    expect(rs).toMatch(/Ok\(t\) if t\.is_symlink\(\) => std::fs::metadata\(&path\)\.is_ok_and\(\|m\| m\.is_dir\(\)\)/);
    expect(rs).toContain('fn the_folder_picker_lists_links_to_folders_and_never_loops');
  });
});

describe('item 26: a thread with no project becomes a project', () => {
  it('is in its menu, and makes the project from its folder with the thread in it', async () => {
    const a = await app('worst');
    const tid = 't-undo';
    expect(a.shells.get(tid)?.projectId).toBeUndefined();
    const item = acts(menuFor(a, at(`t:${tid}`), () => {})?.items).find((x) => x.label === WR26P.makeProject);
    expect(item).toBeTruthy();
    item!.run!();
    expect(pj.open).toEqual({ kind: 'fromThread', threadId: tid });
    const r = await a.engine.call('project.fromThread', { threadId: tid, name: 'tide-notes' });
    expect(r.project.name).toBe('tide-notes');
    await until(() => a.shells.get(tid)?.projectId === r.project.id);
    expect(a.projects.some((p) => p.id === r.project.id)).toBe(true);
    // In a project now: not offered again.
    expect(acts(menuFor(a, at(`t:${tid}`), () => {})?.items).some((x) => x.label === WR26P.makeProject)).toBe(false);
  });

  it('is not offered for a bot’s thread, and a working thread is refused in words', async () => {
    const a = await app('demo');
    expect(acts(menuFor(a, at('t:t-lumi'), () => {})?.items).some((x) => x.label === WR26P.makeProject)).toBe(false);
    await expect(a.engine.call('project.fromThread', { threadId: 't-lumi', name: 'x' })).rejects.toThrow(/finished/);
  });
});

describe('item 25: moving a project to another computer', () => {
  it('is in a project’s menu, says what moves and stays, moves it, and marks it moved only at the end', async ({ onTestFinished }) => {
    const a = await app('demo');
    // A working thread blocks a move, in words.
    const busy = await a.engine.call('project.movePlan', { id: 'p-relay', to: 'm-buildbox' });
    expect(busy.blocked?.[0]).toMatch(/working/);
    const pid = 'p-site';
    const item = acts(menuFor(a, at(`p:${pid}`), () => {})?.items).find((x) => x.label === WR26P.move);
    expect(item).toBeTruthy();
    item!.run!();
    expect(pj.open).toEqual({ kind: 'move', id: pid });
    // To an offline computer: blocked, in words.
    const off = await a.engine.call('project.movePlan', { id: pid, to: 'm-workpc' });
    expect(off.blocked?.some((b) => /can’t be reached/.test(b))).toBe(true);
    const plan = await a.engine.call('project.movePlan', { id: pid, to: 'm-buildbox' });
    expect(plan.blocked).toBeUndefined();
    expect(plan.git?.branch).toBeTruthy();
    expect(plan.stays.some((s) => /kept as it is/.test(s))).toBe(true);
    const jobs: P.ProjectJob[] = [];
    a.engine.listen((f) => void (f.event === 'project.job' && jobs.push(f.data.job)));
    vi.useFakeTimers();
    onTestFinished(() => { vi.useRealTimers(); });
    const { job } = await a.engine.call('project.move', { id: pid, to: 'm-buildbox' });
    expect(job.kind).toBe('move');
    expect(a.project(pid)?.moved).toBeUndefined();
    await until(() => jobs.some((j) => j.id === job.id && j.state === 'done'));
    await until(() => !!a.project(pid)?.moved);
    const moved = a.project(pid)!.moved!;
    expect(moved.machineId).toBe('m-buildbox');
    const there = a.project(moved.projectId);
    expect(there?.machineId).toBe('m-buildbox');
    // Its threads are there as history, done and idle; the ones here stay.
    const here = [...a.shells.values()].filter((s) => s.projectId === pid).length;
    const copied = [...a.shells.values()].filter((s) => s.projectId === moved.projectId);
    expect(copied.length).toBe(here);
    expect(copied.every((s) => s.run === 'idle' && s.done)).toBe(true);
    // Moved: not offered again, and a second move is refused.
    expect(acts(menuFor(a, at(`p:${pid}`), () => {})?.items).some((x) => x.label === WR26P.move)).toBe(false);
    await expect(a.engine.call('project.move', { id: pid, to: 'm-buildbox' })).rejects.toThrow(/moved to build-box already/);
  });

  it('is offered in Settings, Projects, and the moved mark is shown there', () => {
    const s = read('screens/settings/Projects.svelte');
    expect(s).toContain("openProjects({ kind: 'move', id: p.id })");
    expect(s).toContain('WR26P.movedMark(p.moved.machineName)');
  });
});

describe('the files of round 26’s projects lane carry no colour of their own', () => {
  const FILES = [
    'projects/FolderPick.svelte',
    'projects/MakeProject.svelte',
    'projects/MoveSheet.svelte',
    'projects/projects-r26.css',
    'words-r26-projects.ts',
    'protocol/types-project-move.ts',
    'protocol/schema-project-move.ts',
    'devices/PairCard.svelte',
  ];
  const NAMED = 'white|black|red|green|blue|yellow|orange|purple|gray|grey|silver|navy|teal|maroon|olive|lime|aqua|fuchsia|pink|brown|gold';
  const LITERALS = [
    /#[0-9a-fA-F]{3,8}\b(?![\w-])/,
    /\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(/,
    new RegExp(`(?:color|background(?:-color)?|border(?:-[a-z]+)?|fill|stroke|outline(?:-color)?)\\s*:\\s*[^;]*\\b(?:${NAMED})\\b`, 'i'),
  ];
  const strip = (s: string) => s.replace(/\/\*[\s\S]*?\*\//g, '').replace(/<!--[\s\S]*?-->/g, '').replace(/(^|[^:])\/\/.*$/gm, '$1');
  for (const f of FILES)
    it(f, () => {
      const bad = strip(read(f))
        .split('\n')
        .map((l, i) => [i + 1, l] as const)
        // A token's name (`var(--color-red)`) is no colour of its own.
        .filter(([, l]) => LITERALS.some((r) => r.test(l.replace(/var\(--[\w-]+\)/g, 'var()'))));
      expect(bad.map(([n, l]) => `${f}:${n}: ${l.trim()}`)).toEqual([]);
    });
});
