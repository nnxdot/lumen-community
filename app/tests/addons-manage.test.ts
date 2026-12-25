// Round 19, lane addons-manage: the words for permissions, the file's caps, the grant helpers, and the safety lines
// this lane touches (ADDONS.md §1.4 to §1.9), each test named for its line.
import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { addWords, grantLines, notGranted, partsByDevice, WAD } from '../src/lib/addons-manage/words';
import { CAPS, parseFile } from '../src/lib/addons-manage/file';
import { CALLS, allTicks, grantCount, ticked, withOne } from '../src/lib/addons-manage/store.svelte';
import { handle } from '../src/lib/engine/mock/addons';
import type { Permissions } from '../src/lib/addons-manage/standin';

const DIR = join(__dirname, '../src/lib/addons-manage');
const sources = () => readdirSync(DIR).filter((f) => /\.(ts|svelte)$/.test(f)).map((f) => [f, readFileSync(join(DIR, f), 'utf8')] as const);
const ALL: Permissions = { threads: 'write', net: ['api.vercel.com', '*.sentry.io'], files: [{ project: '*', path: 'logs/**', mode: 'read' }, { project: 'web', path: 'src/**', mode: 'write' }], commands: true, notify: true, secrets: ['TOKEN'], events: ['turn.finished'] };

/** A stand-in engine inside: its threads, events and guest switch. */
function inside(guest = false) {
  const events: [string, unknown][] = [];
  const t = { shell: { id: 't1', run: 'idle', attention: { kind: 'none', at: 0 } }, pending: [] as unknown[] };
  return { x: { w: {}, threads: new Map([['t1', t]]), opts: { guest }, emit: (e: string, d: unknown) => events.push([e, d]) } as never, events, t };
}
const manifest = (extra: Record<string, unknown> = {}) => ({ format: 'lumen-addon/1', id: 'demo', name: 'Demo', version: '1.0.0', parts: [{ kind: 'pane', id: 'p', title: 'Demo' }], permissions: ALL, logic: 'logic.js', ...extra });

describe('the words for each permission', () => {
  it('names every permission in plain words, with what it really lets it do', () => {
    const l = grantLines(ALL, 'Demo');
    expect(l.map((x) => x.key)).toEqual(['threads', 'files', 'files', 'net', 'secrets', 'commands', 'notify', 'events']);
    const text = l.map((x) => `${x.title}. ${x.text}`).join('\n');
    expect(text).toContain('marked as from Demo, never as from you or an agent');
    expect(text).toContain('any address ending in sentry.io');
    expect(text).toContain('Anything it can read could be sent there');
    expect(text).toContain('It can never allow a request, answer one, or change an access level');
    expect(text).toContain('nothing asks you first');
    expect(text).toContain("you can't read it back");
    for (const x of l) {
      expect(x.title.length, x.title).toBeLessThanOrEqual(40);
      // UI-RULES §12: straight quotes, no dash as punctuation, no brackets as punctuation.
      expect(`${x.title} ${x.text}`).not.toMatch(/[‘’“”–—()]/);
    }
  });
  it('says what a held update adds, naming its new permissions', () => {
    expect(addWords('permission:commands', { commands: true }, 'Demo')).toMatch(/^Run commands: /);
    expect(addWords('part:hook', undefined, 'Demo')).toBe('Code that runs when something happens.');
  });
  it('puts each part under every device it names', () => {
    const g = partsByDevice([{ kind: 'pane', id: 'a', on: ['computer'], active: true }, { kind: 'share', id: 'b', on: ['phone', 'fold'], active: true }, { kind: 'card', id: 'c', on: ['all'], active: true }]);
    expect(g.map((x) => [x.device, x.parts.map((p) => p.id).join('')])).toEqual([['computer', 'ac'], ['phone', 'bc'], ['fold', 'bc']]);
  });
});

describe('the safety lines this lane draws', () => {
  it('safety_4_nothing_on_these_screens_allows_a_request', () => {
    // The screens call only these methods; none answers a request (but Not now, which puts its own card away as a
    // deny), changes an access level, or adds an allow rule.
    expect([...CALLS].sort()).toEqual(['addon.allow', 'addon.check', 'addon.enable', 'addon.example', 'addon.export', 'addon.install', 'addon.manage', 'addon.remove', 'addon.revoke', 'addon.secret', 'addons.examples', 'addons.list', 'pending.answer']);
    for (const [f, s] of sources()) {
      expect(s, f).not.toMatch(/engine\.call\(\s*'/);
      expect(s, f).not.toMatch(/app\.(allow|deny|answer)\(|'thread\.update'|'project\.grant|access:/);
    }
    const store = readFileSync(join(DIR, 'store.svelte.ts'), 'utf8');
    expect(store.match(/'pending\.answer', \{[^}]*\}/g)).toEqual(["'pending.answer', { id: pendingId, decision: 'deny' }"]);
  });
  it('safety_4_the_stand_in_never_lets_an_answer_add_an_add_on', async () => {
    const { x, t } = inside();
    const r = (await handle(x, 'addon.write', { threadId: 't1', manifest: manifest(), files: {} })) as { pendingId: string };
    await expect(handle(x, 'pending.answer', { id: r.pendingId, decision: 'allow' })).rejects.toThrow(/only by Allow/);
    expect(t.pending.length).toBe(1);
    await handle(x, 'pending.answer', { id: r.pendingId, decision: 'deny' });
    expect(t.pending.length).toBe(0);
    const list = (await handle(x, 'addons.list', {})) as { addons: { id: string }[] };
    expect(list.addons.some((a) => a.id === 'demo')).toBe(false);
  });
  it('safety_5_secrets_are_set_only', async () => {
    // No call reads a secret back, and the field holds no value once sent.
    expect(CALLS.filter((c) => /secret/.test(c))).toEqual(['addon.secret']);
    const row = readFileSync(join(DIR, 'SecretRow.svelte'), 'utf8');
    expect(row).toMatch(/type=\{shown \? 'text' : 'password'\}/);
    expect(row).toMatch(/const v = value;\s+value = '';/);
    expect(row).toContain('autocomplete="off"');
    const { x } = inside();
    await handle(x, 'addon.secret', { id: 'deploy-status', name: 'VERCEL_TOKEN', value: 'tok-123' });
    const all = JSON.stringify([await handle(x, 'addons.list', {}), await handle(x, 'addon.export', { id: 'deploy-status' })]);
    expect(all).not.toContain('tok-123');
    expect(all).toContain('"secretsSet":["VERCEL_TOKEN"]');
    await expect(handle(x, 'addon.secret', { id: 'sentry-tail', name: 'SENTRY_TOKEN', value: 'x' })).rejects.toThrow(/not one of its granted/);
  });
  it('safety_6_a_guest_gets_no_add_ons', async () => {
    const { x } = inside(true);
    expect(await handle(x, 'addons.list', {})).toEqual({ addons: [] });
    for (const m of ['addon.allow', 'addon.install', 'addon.enable', 'addon.secret', 'addon.export', 'addons.examples']) await expect(handle(x, m, { id: 'standup' }), m).rejects.toThrow();
    const part = readFileSync(join(DIR, 'AddonsPart.svelte'), 'utf8');
    expect(part).toMatch(/\{#if guest\}[\s\S]*WAD\.guest[\s\S]*\{:else\}/);
  });
  it('safety_7_a_file_comes_as_screens_only', async () => {
    const file = { format: 'lumen-addon-file/1', manifest: manifest(), files: { 'addon.json': 'e30=' } };
    const pre = parseFile(JSON.stringify(file), 0);
    expect('preview' in pre && pre.preview.origin).toBe('imported');
    expect('preview' in pre && pre.preview.granted).toEqual({});
    const { x } = inside();
    // Core's shape (joined at merge): `{addon}`.
    const a = ((await handle(x, 'addon.install', { file })) as { addon: { origin: string; granted: Permissions; parts: { kind: string; active: boolean }[] } }).addon as { origin: string; granted: Permissions; parts: { kind: string; active: boolean }[] };
    expect(a.origin).toBe('imported');
    expect(a.granted).toEqual({});
    // The import page reads its asks; it has no ticks and its key grants nothing.
    const page = readFileSync(join(DIR, 'InstallPage.svelte'), 'utf8');
    expect(page).toMatch(/mode=\{example \? 'tick' : 'read'\}/);
    expect(page).toMatch(/st\.install\(file\)/);
    // An add-on's page grants one permission at a time: Grant adds exactly one key to what is granted.
    expect(withOne({ notify: true }, ALL, 'net')).toEqual({ notify: true, net: ALL.net });
    expect(notGranted(ALL, { threads: 'read', notify: true })).toEqual(['threads', 'net', 'files', 'commands', 'secrets', 'events']);
    const perms = readFileSync(join(DIR, 'Perms.svelte'), 'utf8');
    expect(perms).not.toMatch(/grant all|grantAll|allowAll/i);
    // An install card grants what is ticked, never more than was asked (Amendment 2.2: each host, path and secret on
    // its own).
    expect(ticked(ALL, allTicks(ALL))).toEqual(ALL);
    expect(ticked(ALL, new Set(['notify', 'net:*.sentry.io', 'files:1', 'net:evil.example', 'secrets:OTHER']))).toEqual({ notify: true, net: ['*.sentry.io'], files: [ALL.files![1]] });
    expect(grantCount(ticked(ALL, new Set(['notify', 'net:*.sentry.io'])))).toBe(2);
  });
  it('safety_8_an_update_that_asks_for_more_waits', async () => {
    const { x } = inside();
    const list = (await handle(x, 'addons.list', {})) as { addons: { id: string; version: string; held?: { version: string; adds: string[] } }[] };
    const d = list.addons.find((a) => a.id === 'deploy-status')!;
    expect(d.version).toBe('1.0.0');
    // The engine's one-permission names (ADDONS.md §11).
    expect(d.held?.adds).toContain('commands');
    const page = readFileSync(join(DIR, 'AddonPage.svelte'), 'utf8');
    expect(page).toContain('WAD.heldLine');
    expect(WAD.heldLine).toMatch(/keeps running until you allow/);
    const a = ((await handle(x, 'addon.allow', { id: 'deploy-status', version: '1.1.0', grant: { commands: true, net: ['api.vercel.com'], notify: true, secrets: ['VERCEL_TOKEN'] } })) as { addon: { version: string; held?: unknown; granted: Permissions } }).addon;
    expect(a.version).toBe('1.1.0');
    expect(a.held).toBeUndefined();
    expect(a.granted.commands).toBe(true);
  });
  it('safety_9_a_file_past_the_caps_is_refused_before_it_is_sent', () => {
    const big = 'A'.repeat(Math.ceil(((CAPS.file + 10) * 4) / 3));
    const r = parseFile(JSON.stringify({ format: 'lumen-addon-file/1', manifest: manifest(), files: { 'a.png': big, 'b.png': big, 'c.png': big } }), 0);
    expect('problems' in r && r.problems).toEqual([WAD.capFile('a.png'), WAD.capFile('b.png'), WAD.capFile('c.png'), WAD.capBundle]);
    const many = Object.fromEntries(Array.from({ length: 201 }, (_, i) => [`f${i}.md`, 'eA==']));
    expect(parseFile(JSON.stringify({ format: 'lumen-addon-file/1', manifest: manifest(), files: many }), 50)).toEqual({ problems: [WAD.capFiles(201), WAD.capCount] });
    expect(parseFile('{"not": "a file"}', 0)).toEqual({ problems: [WAD.notAFile] });
  });
});

describe('Amendment 2', () => {
  it('examples install as hers with nothing granted until Allow', async () => {
    const { x } = inside();
    const ex = (await handle(x, 'addons.examples', {})) as { examples: { id: string; asked?: Permissions }[] };
    expect(ex.examples.length).toBe(6);
    const rt = ex.examples.find((e) => e.id === 'run-tests')!;
    // As the engine does: an install card, nothing installed until addon.allow.
    const a = ((await handle(x, 'addon.example', { id: 'run-tests' })) as { pending: { addon: { origin: string; granted: Permissions; parts: { active: boolean; why?: string }[] } } }).pending.addon;
    expect(a.origin).toBe('mine');
    expect(a.granted).toEqual({});
    const b = ((await handle(x, 'addon.allow', { id: 'run-tests', version: '1.0.0', grant: ticked(rt.asked!, new Set(['commands', 'notify'])) })) as { addon: { granted: Permissions; parts: { active: boolean; why?: string }[] } }).addon;
    expect(b.granted).toEqual({ commands: true, notify: true });
    // A part that lacks a permission it needs is off and says why.
    expect(b.parts[0]).toMatchObject({ active: false, why: 'it needs Know when things happen, not granted' });
  });
  it('a grant is never more than was asked', async () => {
    const { x } = inside();
    const a = ((await handle(x, 'addon.allow', { id: 'sentry-tail', version: '1.0.0', grant: { net: ['*.sentry.io', 'evil.example'], commands: true } })) as { addon: { granted: Permissions } }).addon;
    expect(a.granted).toEqual({ net: ['*.sentry.io'] });
  });
});
