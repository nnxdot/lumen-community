import { expect, it, vi } from 'vitest';
import { MockEngine, ROUND2 } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { check } from '../src/lib/protocol/schema';
import { REVIEW_BOARD_METHODS } from '../src/lib/protocol/schema-review';
import { GhPages } from '../src/lib/screens/git/gh-pages.svelte';
import { chooseRepo, pages, rv, sources } from '../src/lib/screens/review/board.svelte';
import type { App } from '../src/lib/state/app.svelte';

function setup() {
  const call = vi.fn();
  const fail = vi.fn();
  return { call, fail, app: { engine: { call, listen: vi.fn() }, fail } as unknown as App };
}

it('keeps one page, retries a failed cursor and ignores stale repository/filter responses', async () => {
  const { app, call, fail } = setup();
  const list = new GhPages('gh.prs');
  let finish!: (v: unknown) => void;
  call.mockReturnValueOnce(new Promise((resolve) => (finish = resolve)));
  const old = list.start(app, { repo: 'a/b' }, 'open', fail);
  const first = { repo: 'c/d', prs: [], next: 'opaque' };
  call.mockResolvedValueOnce(first);
  await list.start(app, { repo: 'c/d' }, 'done', fail);
  finish({ repo: 'a/b', prs: [] });
  await old;
  expect(list.reply).toEqual(first);
  expect(call).toHaveBeenCalledTimes(2);
  call.mockRejectedValueOnce(new Error('offline'));
  expect(await list.move(true)).toBe(false);
  expect(list.page).toBe(1);
  expect(list.reply).toEqual(first);
  call.mockResolvedValueOnce({ repo: 'c/d', prs: [] });
  const next = list.move(true);
  expect(await list.move(true)).toBe(false);
  await next;
  expect(call).toHaveBeenLastCalledWith('gh.prs', { repo: 'c/d', state: 'done', limit: 20, after: 'opaque' });
  expect(list.page).toBe(2);
  expect(await list.move(true)).toBe(false);
  await list.move(false);
  expect(list.reply).toEqual(first);
  expect(call).toHaveBeenCalledTimes(4);
});

it('pages the overview locally before asking for one matching source, discarding a late reply on switch', async () => {
  const { app, call } = setup();
  const a = { repo: 'a/b', prs: true, after: 'first' };
  const b = { repo: 'c/d', prs: true, after: 'second' };
  rv.board = { at: 1, repos: [], alerts: [], issues: [], prs: [], next: [a, b, { ...a, prs: false }] };
  rv.tab = 'prs';
  chooseRepo(app, null);
  await pages.move(app, true, 21);
  expect(call).not.toHaveBeenCalled();
  expect(pages.offset).toBe(20);
  call.mockResolvedValueOnce({ next: [{ ...a, after: 'third' }] });
  await pages.move(app, true, 21);
  expect(call).toHaveBeenCalledWith('review.board', { page: a });
  expect(pages.queue()[0]).toEqual(b);
  await pages.move(app, false, 21);
  expect(pages.extra).toBeNull();
  expect(pages.offset).toBe(20);
  chooseRepo(app, 'C/D');
  expect(sources('prs')).toEqual([b]);
  expect(sources('issues')).toEqual([]);
  call.mockResolvedValueOnce({ prs: [] });
  const late = pages.move(app, true, 8);
  expect(call).toHaveBeenLastCalledWith('review.board', { page: b });
  chooseRepo(app, 'a/b');
  expect(await late).toBe(false);
  expect(pages.extra).toBeNull();
  expect(pages.busy).toBe(false);
  expect(pages.offset).toBe(0);
});

it('pages the large mock board without replacing the overview or repeating its rows', async () => {
  const m = new MockEngine(world('worst'), { still: true, features: ROUND2 });
  await m.hello({ token: 't', client: { name: 'test', version: '0' } });
  await m.sync();
  const overview = await m.call('review.board', {});
  const page = overview.next!.find((p) => p.prs)!;
  const first = overview.prs.filter((x) => x.repo === page.repo);
  expect(first).toHaveLength(8);
  const more = await m.call('review.board', { page });
  const spec = REVIEW_BOARD_METHODS['review.board']!;
  expect(check(spec.params, { page }, true)).toEqual([]);
  expect(check(spec.reply, more, true)).toEqual([]);
  expect(more.prs.length).toBeGreaterThan(0);
  expect(more.prs.length).toBeLessThanOrEqual(20);
  expect(more.issues).toEqual([]);
  expect(more.prs.every((x) => x.repo === page.repo && !first.some((y) => y.number === x.number))).toBe(true);
  expect(await m.call('review.board', {})).toEqual(overview);
});
