import { afterEach, expect, it, vi } from 'vitest';
import type { App } from '../src/lib/state/app.svelte';
import { ghGet, warmPage } from '../src/lib/screens/git/gh-cache';

const place = { repo: 'owner/repo' };
const params = { ...place, state: 'open' as const, limit: 20 };
const reply = (repo: string) => ({ repo, issues: [] });

function testApp() {
  let reset = () => {};
  const call = vi.fn();
  const engine = {
    listen(fn: (event: { event: string }) => void) {
      reset = () => fn({ event: 'github' });
    },
    call,
  };
  const app = { engine, projects: [], shells: new Map() } as unknown as App;
  return { app, call, reset: () => reset() };
}
afterEach(() => vi.restoreAllMocks());

it('shares the tab preview and open read and refreshes a stale view', async () => {
  const { app, call } = testApp();
  const now = vi.spyOn(Date, 'now').mockReturnValue(100);
  call.mockResolvedValueOnce(reply('first')).mockResolvedValueOnce(reply('second'));
  warmPage(app, { ...place, k: 'issues' });
  expect(await ghGet(app, 'gh.issues', params)).toEqual(reply('first'));
  expect(call).toHaveBeenCalledTimes(1);
  now.mockReturnValue(30_000);
  const updated = vi.fn();
  const old = ghGet(app, 'gh.issues', params, false, updated);
  const other = vi.fn();
  expect(await ghGet(app, 'gh.issues', params, false, other)).toEqual(reply('first'));
  expect(await old).toEqual(reply('first'));
  await vi.waitFor(() => expect(updated).toHaveBeenCalledWith(reply('second')));
  expect(other).toHaveBeenCalledWith(reply('second'));
  expect(call).toHaveBeenCalledTimes(2);
});

it('keeps accounts separate and ignores late cache fills across a sign-in change', async () => {
  const a = testApp();
  const b = testApp();
  const slow = Promise.withResolvers<ReturnType<typeof reply>>();
  a.call.mockReturnValueOnce(slow.promise).mockResolvedValueOnce(reply('new'));
  b.call.mockResolvedValueOnce(reply('other'));
  const first = ghGet(a.app, 'gh.issues', params);
  a.reset();
  expect(await ghGet(a.app, 'gh.issues', params)).toEqual(reply('new'));
  slow.resolve(reply('previous'));
  await first;
  expect(await ghGet(a.app, 'gh.issues', params)).toEqual(reply('new'));
  expect(await ghGet(b.app, 'gh.issues', params)).toEqual(reply('other'));
});

it('a refresh after a write wins over the outstanding request', async () => {
  const { app, call } = testApp();
  const slow = Promise.withResolvers<ReturnType<typeof reply>>();
  call.mockReturnValueOnce(slow.promise).mockResolvedValueOnce(reply('edited'));
  const first = ghGet(app, 'gh.issues', params);
  expect(await ghGet(app, 'gh.issues', params, true)).toEqual(reply('edited'));
  slow.resolve(reply('old'));
  await first;
  expect(await ghGet(app, 'gh.issues', params)).toEqual(reply('edited'));
});
