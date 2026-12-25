// The Files panel (PROTOCOL-2.md, "The Files panel"): the mock answers as the engine does (a folder at a time, folders
// first, only Markdown and .mcp.json written and only over the version the edit began from, the engine's refusals), the
// replies hold to the protocol's shapes, and the tree's rows say what the panel draws.
import { describe, expect, it } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { FILES_METHODS } from '../src/lib/protocol/schema-files';
import { check } from '../src/lib/protocol/schema';
import { baseName, dirOf, isMarkdown, isPicture } from '../src/lib/screens/files/files.svelte';

async function engine(data = 'demo') {
  const m = new MockEngine(world(data as never), { still: true, speed: 0 });
  await m.call('hello', { token: 'test', client: { name: 'test', version: '0' } });
  return m;
}

describe("the mock's Files panel", () => {
  it('lists a folder at a time, folders first, in the protocol shape', async () => {
    const m = await engine();
    const top = await m.call('files.list', { threadId: 't-limits', dir: '' });
    expect(check(FILES_METHODS['files.list']!.reply, top, true)).toEqual([]);
    const kinds = top.entries.map((e) => e.kind);
    expect(kinds.indexOf('file')).toBeGreaterThan(kinds.lastIndexOf('folder'));
    expect(top.entries.some((e) => e.name === 'AGENTS.md')).toBe(true);
    expect(top.entries.some((e) => e.name === 'CLAUDE.md')).toBe(false);
    const src = await m.call('files.list', { threadId: 't-limits', dir: 'src' });
    expect(src.entries.map((e) => e.name)).toContain('store.ts');
  });

  it('refuses every way out of the folder, as the engine does', async () => {
    const m = await engine();
    for (const p of ['../x.md', '/etc/passwd', 'a/../b.md', 'C:/x.md', 'a\\b.md', '~/x.md', 'a//b.md', './a.md'])
      await expect(m.call('files.read', { threadId: 't-limits', path: p })).rejects.toThrow(/inside the thread's own folder/);
  });

  it('writes only Markdown and .mcp.json, and only over the version the edit began from', async () => {
    const m = await engine();
    const r = await m.call('files.read', { threadId: 't-limits', path: 'AGENTS.md' });
    expect(check(FILES_METHODS['files.read']!.reply, r, true)).toEqual([]);
    expect(r.editable).toBe(true);
    const w = await m.call('files.write', { threadId: 't-limits', path: 'AGENTS.md', text: r.text + 'More.\n', version: r.version });
    expect(check(FILES_METHODS['files.write']!.reply, w, true)).toEqual([]);
    await expect(m.call('files.write', { threadId: 't-limits', path: 'AGENTS.md', text: 'stale', version: r.version })).rejects.toThrow(/changed since/);
    await expect(m.call('files.write', { threadId: 't-limits', path: 'src/store.ts', text: 'x' })).rejects.toThrow(/only Markdown/);
    await expect(m.call('files.write', { threadId: 't-limits', path: 'AGENTS.md', text: 'again' })).rejects.toThrow(/already/);
    await m.call('files.write', { threadId: 't-limits', path: 'CLAUDE.md', text: '# New\n' });
    expect((await m.call('files.read', { threadId: 't-limits', path: 'CLAUDE.md' })).text).toBe('# New\n');
    expect((await m.call('files.read', { threadId: 't-limits', path: 'logs/build.log' })).kind).toBe('big');
    expect((await m.call('files.read', { threadId: 't-limits', path: 'src/store.ts' })).editable).toBe(false);
  });

  it('never opens a program in its own app', async () => {
    const m = await engine();
    await expect(m.call('files.open', { threadId: 't-limits', path: 'scripts/build.sh', how: 'app' })).rejects.toThrow(/would run/);
    expect(check(FILES_METHODS['files.open']!.reply, await m.call('files.open', { threadId: 't-limits', path: 'scripts/build.sh', how: 'reveal' }), true)).toEqual([]);
  });

  it("the worst data has a folder of 50,000 files, a page at a time", async () => {
    const m = await engine('worst');
    const g = await m.call('files.list', { threadId: 't-limits', dir: 'generated', from: 49_500 });
    expect(g.total).toBe(50_000);
    expect(g.entries.length).toBe(500);
  });
});

describe('the panel’s file kinds', () => {
  it('tells pictures, Markdown, names and folders', () => {
    expect(isPicture('out/logo.SVG')).toBe(true);
    expect(isPicture('a.txt')).toBe(false);
    expect(isMarkdown('docs/Guide.md')).toBe(true);
    expect(baseName('a/b/c.ts')).toBe('c.ts');
    expect(dirOf('a/b/c.ts')).toBe('a/b');
    expect(dirOf('c.ts')).toBe('');
  });
});
