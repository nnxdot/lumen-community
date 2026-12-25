import { describe, expect, it, vi } from 'vitest';
import { guestCode } from '../src/lib/devices/set';
import type { App } from '../src/lib/state/app.svelte';
import { findKeys, type KeyGroup } from '../src/lib/screens/settings/keys-r23s';

function owner(supported = true) {
  const call = vi.fn(async () => ({ enabled: true, devices: [], addresses: [] }));
  const app = { has: (key: string) => supported && key === 'guest-scope', engine: { call }, fail: vi.fn() } as unknown as App;
  return { app, call };
}

describe('Guest invitations', () => {
  it('never sends scope to an engine that could silently ignore it', async () => {
    const { app, call } = owner(false);
    await guestCode(app, { threadId: 't-private' });
    await guestCode(app, { all: true });
    expect(call).not.toHaveBeenCalled();
  });
  it('requires an explicit choice to create an all-conversations code', async () => {
    const { app, call } = owner();
    await guestCode(app, { threadId: ' ' });
    expect(call).not.toHaveBeenCalled();
    await guestCode(app, { threadId: 't-1' });
    await guestCode(app, { threadId: 't-1' });
    await guestCode(app, { all: true });
    expect(call.mock.calls).toEqual([
      ['remote.pair.guest', { threadId: 't-1' }],
      ['remote.pair.guest', { threadId: 't-1' }],
      ['remote.pair.guest', {}],
    ]);
  });
});

it('matches cross-platform shortcut names with a multi-key chord', () => {
  const groups: KeyGroup[] = [{ id: 'edit', icon: '', rows: [{ alts: [['Ctrl', 'Shift', 'K']], what: 'Search' }] }];
  for (const chord of ['Ctrl+Shift+K', 'Command Shift K', '⌘⇧K']) expect(findKeys(groups, chord)).toEqual(groups);
});
