// Round 26 (Sam's 45, lane head's shell/tauri.ts): on a phone GitHub's device page opens in a browser tab over Lumen
// (the opener's in-app browser, Android's Custom Tab), never in GitHub's own app; every other link as before, and a
// computer opens every link in its browser. Run against the opener's call only: no device was used.
import { afterEach, describe, expect, it, vi } from 'vitest';

const calls: [string, unknown][] = [];
vi.mock('@tauri-apps/api/core', () => ({ invoke: async (cmd: string, args?: unknown) => void calls.push([cmd, args]) }));

async function shellOn(ua: string) {
  vi.resetModules();
  calls.length = 0;
  vi.stubGlobal('navigator', { userAgent: ua, maxTouchPoints: 0, platform: '' });
  vi.stubGlobal('window', {});
  return (await import('../src/lib/shell/tauri')).shell;
}
afterEach(() => vi.unstubAllGlobals());

const DEVICE = 'https://github.com/login/device';
describe("GitHub's device page (45)", () => {
  it('opens in a tab over the app on a phone', async () => {
    const s = await shellOn('Mozilla/5.0 (Linux; Android 16; SM-F966B) AppleWebKit/537.36 Chrome/140 Mobile Safari/537.36');
    await s.openLink(DEVICE);
    await s.openLink(`${DEVICE}?skip_account_picker=true`);
    await s.openLink('https://github.com/sam/lumen');
    await s.openLink('https://github.com/login/device-other');
    expect(calls).toEqual([
      ['plugin:opener|open_url', { url: DEVICE, with: 'inAppBrowser' }],
      ['plugin:opener|open_url', { url: `${DEVICE}?skip_account_picker=true`, with: 'inAppBrowser' }],
      ['plugin:opener|open_url', { url: 'https://github.com/sam/lumen' }],
      ['plugin:opener|open_url', { url: 'https://github.com/login/device-other' }],
    ]);
  });
  it('opens in the browser on a computer, and nothing but http and https opens', async () => {
    const s = await shellOn('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15');
    await s.openLink(DEVICE);
    await s.openLink('javascript:alert(1)');
    expect(calls).toEqual([['plugin:opener|open_url', { url: DEVICE }]]);
  });
});
