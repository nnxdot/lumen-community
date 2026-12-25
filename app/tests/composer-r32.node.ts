// Run directly with node --test tests/composer-r32.node.ts. No engine, storage, app or provider.
import type { App, NewThread } from '../src/lib/state/app.svelte';
import type { Draft } from '../src/lib/state/work.svelte';
import type { AgentEntry } from '../src/lib/protocol/types';
import type { Source } from '../src/lib/screens/compose/inline-draft';
import { activeField, capture, originOf } from '../src/lib/screens/compose/capture.ts';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { preview, reposition, wrapSelection } from '../src/lib/screens/compose/inline-draft.ts';
import { promptLink, readPrompt, openPrompt } from '../src/lib/screens/compose/prompt-link.ts';
import { followUp, sendWindow, moveOn } from '../src/lib/screens/compose/writing-aids.ts';
import { syncImages } from '../src/lib/screens/compose/image-references.ts';

test('undo cancels before dispatch and expiry runs once at five seconds', t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let count = 0;
  const cancel = sendWindow(() => count++);
  t.mock.timers.tick(4999);
  assert.equal(count, 0);
  cancel();
  t.mock.timers.tick(1);
  assert.equal(count, 0);
  sendWindow(() => count++);
  t.mock.timers.tick(4999);
  assert.equal(count, 0);
  t.mock.timers.tick(1);
  assert.equal(count, 1);
  t.mock.timers.tick(10000);
  assert.equal(count, 1);
});

test('moving on waits for success, respects navigation and newer drafts', () => {
  const next = (current: string) => current === 'a' ? 'b' : undefined;
  assert.equal(moveOn(true, 'a', 'a', false, next), 'b');
  assert.equal(moveOn(false, 'a', 'a', false, next), undefined);
  assert.equal(moveOn(true, 'a', 'b', false, next), undefined);
  assert.equal(moveOn(true, 'a', 'a', true, next), undefined);
  assert.equal(moveOn(true, 'b', 'b', false, next), undefined);
});

test('suggestions are local, tied to the latest completed reply, and never echo a command', () => {
  const reply: AgentEntry = { at: 1, steps: [], agentId: 'a', type: 'agent', state: 'done', id: 'r', text: 'I changed `view.ts`.' };
  assert.equal(followUp([reply])!.text, 'How can I verify the changes in view.ts?');
  assert.match(followUp([{ ...reply, text: 'Failed to run `make`' }])!.text, /problem/);
  assert.equal(followUp([{ ...reply, state: 'working' }]), undefined);
  assert.equal(followUp([reply, { type: 'user', at: 2, id: 'u', text: 'go' }]), undefined);
});

test('links round trip Unicode and reject oversized, malformed and active context inputs', () => {
  const p = { text: '🖼️ & + ?\nこんにちは', repo: 'org/repo', model: 'family/model:1' };
  const extra = { ...p, attachments: ['ignored'], access: 'fullAccess' };
  const link = promptLink(extra)!;
  assert.deepEqual(readPrompt(link), p);
  assert.equal(readPrompt(link + '&send=1'), null);
  assert.equal(readPrompt('lumen-community://prompt?d=__'), null);
  assert.equal(promptLink({ text: 'x'.repeat(2000) }), null);
  assert.equal(promptLink({ text: '@[work](lumen:thread/123)' }), null);
  assert.equal(promptLink({ text: 'a', repo: '/home/checkout' }), null);
  const encode = (obj: unknown) => 'lumen-community://prompt?d=' + Buffer.from(JSON.stringify(obj)).toString('base64url');
  for (const bad of [null, { ...p, access: 'auto' }, { ...p, send: true }, { text: 3 }, { text: 'x\0y' }]) {
    assert.equal(readPrompt(encode(bad)), null);
  }
});

test('prompt import opens a new review-only draft with local, unambiguous choices', () => {
  const drafts: NewThread[] = [];
  const app = {
    projects: [{ id: 'p', machineId: 'm', repo: 'owner/repo' }],
    machine: (id: string) => ({ self: id === 'm' }), agents: [{ installed: true, id: 'a', models: [{ id: 'local' }] }],
    openNew: (n: NewThread) => drafts.push(n), warn() {}, say() {},
  } as unknown as App;
  const link = promptLink({ text: 'Review', repo: 'owner/repo', model: 'local' })!;
  openPrompt(app, link);
  assert.deepEqual(drafts[0], { text: 'Review', access: 'plan', agentId: 'a', projectId: 'p', picked: 'p', model: 'local' })!;
  app.projects.push({ ...app.projects[0], id: 'p2' });
  openPrompt(app, link);
  assert.equal(drafts[1].projectId, undefined);
  app.projects = [{ ...app.projects[0], machineId: 'other' }];
  openPrompt(app, link);
  assert.equal(drafts[2].projectId, undefined);
  app.guest = {} as NonNullable<App['guest']>;
  openPrompt(app, link);
  assert.equal(drafts.length, 3);
});

test('repositioning images preserves attachment order, renumbering and stale edit protection', () => {
  const files: Draft[] = [{ key: 'a', size: 5, sent: 0, name: 'a.jpg', mime: 'image/jpeg' }, { key: 'b', size: 5, sent: 0, name: 'b.png', mime: 'image/png' }];
  const { text } = syncImages(files, '🌱 here', 0);
  const refs = new Map<string, Source>(files.map(f => [f.marker!, { kind: 'image', label: f.name, key: f.name }]));
  const piece = preview(text, refs, false)[0].pieces[0];
  const moved = reposition(text, piece, text.length)!;
  assert.equal(moved.text.trim(), '(image 2 png) 🌱 here (image 1 jpg)');
  assert.equal(reposition('new ' + text, piece, 0), undefined);
  assert.equal(reposition(text, piece, 1), undefined);
  assert.equal(syncImages(files, moved.text, 0, files[0]).text.trim(), '(image 1 png) 🌱 here');
  const reverse = preview(moved.text, refs, true)[0].pieces.at(-1)!;
  assert.ok(reposition(moved.text, reverse, 0)!.text.startsWith('(image 1 jpg)'));
});

test('formatted rows expose source offsets, literal code and longest matching context', () => {
  const refs = new Map<string, Source>([['@a', { kind: 'file', key: 'a', label: 'a' }], ['@a b', { kind: 'thread', key: 't', label: 'a b' }]]);
  const text = '# Title\n- one\n2. two\n> @a b\n- [x] done\n```ts\n@a\n```\nhttps://github.com/org/repo/pull/12';
  const rows = preview(text, refs, true);
  assert.deepEqual(rows.map(r => r.style), ['heading', 'list', 'list', 'quote', 'check', 'block', '']);
  assert.deepEqual(rows.flatMap(r => r.pieces).filter(p => p.source).map(p => p.source!.kind), ['thread', 'code', 'pr']);
  for (const piece of rows.flatMap(r => r.pieces)) assert.equal(text.slice(piece.from, piece.to), piece.raw);
  assert.deepEqual(preview('# Title', refs, false), []);
  assert.deepEqual(preview('https://example.org/pull/12', refs, true), []);
});

test('terminal selections preserve embedded fences, line breaks and surrounding words', () => {
  const selection = 'one\n```\ntwo';
  const result = wrapSelection('a' + selection + 'b', 1, selection.length + 1, 'terminal')!;
  const rows = preview(result.text, new Map(), true);
  const piece = rows[1].pieces[0];
  assert.equal(piece.source!.kind, 'terminal');
  assert.equal(piece.source!.key, selection + '\n');
  assert.equal(rows[0].pieces[0].raw, 'a');
  assert.equal(rows[2].pieces[0].raw, 'b');
  assert.ok(reposition(result.text, piece, 0)!.text.startsWith('````terminal'));
});

test('explicit selections stay in their own thread, keep the caret and never clobber composition', () => {
  let value = 'beforeafter';
  const app = { sel: 't', detail: { id: 't', loaded: true, composer: {} } } as unknown as App;
  const draft = app.detail!.composer;
  const source = { path: 'file.ts', line: 7 };
  let composing = true;
  const off = activeField(draft, { read: () => composing ? undefined : { value, pos: 6 }, put: t => value = t });
  assert.equal(capture(app, 't', 'x', source), false);
  composing = false;
  assert.equal(capture(app, 'other', 'x', source), false);
  assert.equal(capture(app, 't', 'x', source), true);
  assert.equal(value, 'before\n```code\nx\n```\nafter');
  assert.deepEqual(originOf(draft, '```code\nx\n```'), source);
  assert.equal(originOf(draft, '```code\ny\n```'), undefined);
  app.guest = {} as NonNullable<App['guest']>;
  assert.equal(capture(app, 't', 'secret', source), false);
  off();
});
