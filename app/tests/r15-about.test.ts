// Round 15 (lane about, docs/reports/R15-ABOUT.md): a phone's system version read from its web view, and Copy details
// on a phone saying which part is the phone and which the computer, while a computer's details stay as they were.
import { describe, expect, it } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { details } from '../src/lib/state/settings';
import { osVersion } from '../src/lib/screens/settings/this-phone';

describe('the phone in the hand', () => {
  it("reads the system's version from a web view's user agent", () => {
    expect(osVersion('android', 'Mozilla/5.0 (Linux; Android 15; Pixel 9 Build/AP3A; wv) AppleWebKit/537.36 Chrome/131.0 Mobile Safari/537.36')).toBe('15');
    expect(osVersion('android', 'Mozilla/5.0 (Linux; Android 14.1.2; SM-F956B) AppleWebKit/537.36')).toBe('14.1.2');
    expect(osVersion('ios', 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15')).toBe('18.1');
    expect(osVersion('ios', 'Mozilla/5.0 (iPad; CPU OS 17_6_1 like Mac OS X) AppleWebKit/605.1.15')).toBe('17.6.1');
    expect(osVersion('android', 'Mozilla/5.0 (X11; Linux x86_64) HeadlessChrome/131.0')).toBeNull();
    expect(osVersion('mac', 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)')).toBeNull();
  });

  it('labels each part of the details on a phone, and keeps a computer\'s as they were', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    const phone = new App(e, new URLSearchParams(), { client: true, machineName: 'Mac mini' });
    await phone.connect();
    const g = await e.call('settings.get', {});
    const lines = details(phone, g, { os: 'android', version: '15' }).split('\n');
    expect(lines[0]).toMatch(/^This phone: Lumen Next [\d.]+, Android 15, /);
    expect(lines[1]).toMatch(new RegExp(`^Connected to: Engine ${g.about.version.replace(/\./g, '\\.')}, protocol `));
    // No names: not the phone's, not the computer's.
    expect(lines.join('\n')).not.toContain('Mac mini');
    expect(lines.join('\n')).not.toContain('Pixel');
    phone.dispose();

    const e2 = new MockEngine(world('demo'), { still: true, speed: 0 });
    const pc = new App(e2);
    await pc.connect();
    const g2 = await e2.call('settings.get', {});
    const own = details(pc, g2, { os: 'android', version: '15' }).split('\n');
    expect(own[0]).toMatch(/^Lumen Next [\d.]+, \w+ layout, a computer, /);
    expect(own[1]).toMatch(/^Engine /);
    expect(own.join('\n')).not.toContain('This phone');
    expect(own.join('\n')).not.toContain('Connected to');
    pc.dispose();
  });
});
