// Round 16, lane ghlinks (Sam: "if agents send paths … they should link and you can click on it"): the paths an agent
// writes, read from its words (every form, Windows and Unix, with a line), the rule for code (a whole code span or a
// whole line of a block, never half a command line), and the MockEngine's paths.check and paths.open, each reply passing
// the protocol's strict checks.
import { beforeEach, describe, expect, it } from 'vitest';
import { pathAt, pathSplit } from '../src/lib/screens/files/path-ref';
import { inline, type Inline } from '../src/lib/markdown/parse';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { check } from '../src/lib/protocol/schema';
import { FILES_METHODS } from '../src/lib/protocol/schema-files';
import type { Method } from '../src/lib/protocol/types';

const HERS = String.raw`C:\Users\dev\Documents\REPOS\demo\build\operator\Live\DEMO\demo-app.exe`;

describe('A whole code span or line that is a path', () => {
  it('reads every form', () => {
    expect(pathAt(HERS)).toEqual({ path: HERS });
    expect(pathAt('C:/Users/dev/demo-app.exe')).toEqual({ path: 'C:/Users/dev/demo-app.exe' });
    expect(pathAt(String.raw`C:\Program Files\Lumen\Lumen.exe`)).toEqual({ path: String.raw`C:\Program Files\Lumen\Lumen.exe` });
    expect(pathAt(String.raw`\\server\share\builds\demo.zip`)).toEqual({ path: String.raw`\\server\share\builds\demo.zip` });
    expect(pathAt('/Users/dev/Developer/lumen')).toEqual({ path: '/Users/dev/Developer/lumen' });
    expect(pathAt('/home/dev/lumen/src/')).toEqual({ path: '/home/dev/lumen/src/' });
    expect(pathAt('~/notes/plan.md')).toEqual({ path: '~/notes/plan.md' });
    expect(pathAt('src/app.ts')).toEqual({ path: 'src/app.ts' });
    expect(pathAt('README.md')).toEqual({ path: 'README.md' });
    expect(pathAt('  "C:\\Program Files\\x.exe"  ')).toEqual({ path: 'C:\\Program Files\\x.exe' });
  });
  it('takes a line and a column off the end', () => {
    expect(pathAt('src/app.ts:42')).toEqual({ path: 'src/app.ts', line: 42 });
    expect(pathAt('src/app.ts:42:7')).toEqual({ path: 'src/app.ts', line: 42, col: 7 });
    expect(pathAt(String.raw`C:\x\y.ts:12`)).toEqual({ path: String.raw`C:\x\y.ts`, line: 12 });
    expect(pathAt('/Users/dev/a.rs:3:1')).toEqual({ path: '/Users/dev/a.rs', line: 3, col: 1 });
  });
  it('never half a command line, an address, a number or a word', () => {
    for (const v of ['npm run build', String.raw`cd C:\Users\dev`, 'ls -la /tmp/x', 'git checkout main', String.raw`C:\x\demo.exe --safe`, '/usr/bin/env -S node', 'https://example.com/a.ts', 'www.example.com/a.ts', '1/2', '2026/12/01', 'foo', 'C:', 'C:12', '-rf/x.ts', 'a b/c.ts', 'and/or', '', '   '])
      expect(pathAt(v), v).toBeNull();
  });
});

describe('Paths in running words', () => {
  const found = (v: string) => pathSplit(v).flatMap((x) => (x.t === 'path' ? [x.ref] : []));
  it('finds them, a sentence’s stop and brackets left out', () => {
    expect(found('Open src/app.ts:42 and /Users/dev/notes.md.')).toEqual([{ path: 'src/app.ts', line: 42 }, { path: '/Users/dev/notes.md' }]);
    expect(found(`It is at ${HERS}, built today.`)).toEqual([{ path: HERS }]);
    expect(found('(see ~/notes/plan.md)')).toEqual([{ path: '~/notes/plan.md' }]);
    expect(found('Look in src/lib/ for it, not in docs/ alone')).toEqual([{ path: 'src/lib/' }]);
    expect(found(String.raw`On a share: \\server\share\a.txt`)).toEqual([{ path: String.raw`\\server\share\a.txt` }]);
  });
  it('keeps the words whole', () => {
    const v = 'Open src/app.ts:42 now.';
    expect(pathSplit(v).map((x) => x.v).join('')).toBe(v);
  });
  it('never a fraction, a speed, and/or, an address, or one name alone', () => {
    for (const v of ['and/or', 'km/s', '1/2', 'w/o', '24/7', 'https://example.com/a/b.ts', 'x.example/a.ts', '/Users', 'TCP/IP', 'a/b/c', 'src/lib'])
      expect(found(v), v).toEqual(v === 'x.example/a.ts' ? [{ path: 'x.example/a.ts' }] : []);
  });
});

describe('The reply reader', () => {
  const kinds = (xs: Inline[]): string[] => xs.flatMap((x) => (x.t === 'path' ? [`path${x.code ? '-code' : ''}:${x.ref.path}`] : 'c' in x ? kinds(x.c) : [x.t]));
  it('a whole code span is a path; a command in code is code', () => {
    expect(kinds(inline('`' + HERS + '`'))).toEqual([`path-code:${HERS}`]);
    expect(kinds(inline('run `npm run build` in `src/app.ts:3`'))).toEqual(['text', 'code', 'text', 'path-code:src/app.ts']);
  });
  it('paths and GitHub short forms in one run of words; never inside a link’s own words', () => {
    expect(kinds(inline('facebook/react#1 is fixed in src/app.ts'))).toEqual(['text', 'text', 'path:src/app.ts']);
    expect(kinds(inline('[src/app.ts](https://example.com)'))).toEqual(['text']);
  });
});

describe('Paths in the MockEngine', () => {
  let e: MockEngine;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const call = async (m: Method, p: any): Promise<any> => {
    const spec = FILES_METHODS[m]!;
    expect(check(spec.params, p, true), `${m} params`).toEqual([]);
    const r = await e.call(m, p as never);
    expect(check(spec.reply, r, true), `${m} reply`).toEqual([]);
    return r;
  };
  let tid = '';
  beforeEach(async () => {
    e = new MockEngine(world('demo'), { still: true, speed: 0 });
    const s = await e.hello({ token: 't', client: { name: 'test', version: '0' } });
    void s;
    const snap = await e.sync();
    tid = (snap as unknown as { threads: { id: string; projectId?: string }[] }).threads.find((t) => t.projectId)!.id;
  });
  it('says in one call which are there, and a device only those in the thread’s folder', async () => {
    const asked = ['src/app.ts', '/home/dev/lumen/scripts/build.sh', 'C:\\Users\\dev\\lumen\\Docs\\usage.md', 'src', HERS, '/home/dev/notes/plan.md', 'src/gone.ts'];
    const r = (await call('paths.check', { threadId: tid, paths: asked })).paths;
    expect(r.map((x: { kind: string }) => x.kind)).toEqual(['file', 'program', 'file', 'folder', 'program', 'file', 'none']);
    expect(r[2].rel).toBe('Docs/usage.md');
    (e as unknown as { w: { pathsDevice?: boolean } }).w.pathsDevice = true;
    const d = (await call('paths.check', { threadId: tid, paths: asked })).paths;
    expect(d.map((x: { kind: string }) => x.kind)).toEqual(['file', 'program', 'file', 'folder', 'none', 'none', 'none']);
    await expect(e.call('paths.open', { threadId: tid, path: 'src/app.ts', how: 'app' } as never)).rejects.toMatchObject({ code: 'unauthorized' });
  });
  it('opens with the computer’s own app, and never runs a program by opening it', async () => {
    await call('paths.open', { threadId: tid, path: HERS, how: 'reveal' });
    await call('paths.open', { threadId: tid, path: HERS, how: 'run' });
    await expect(e.call('paths.open', { threadId: tid, path: HERS, how: 'app' } as never)).rejects.toMatchObject({ code: 'bad-request' });
    await expect(e.call('paths.open', { threadId: tid, path: 'src/app.ts', how: 'run' } as never)).rejects.toMatchObject({ code: 'bad-request' });
  });
});
