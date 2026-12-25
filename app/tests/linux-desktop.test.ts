// What Settings says about a Linux desktop (docs/BUILD.md, "Linux"): a line only where its notices lack something.
import { describe, expect, it } from 'vitest';
import { WLX, noticesLine } from '../src/lib/screens/settings/words-linux';

const d = (tray: boolean, notices: boolean, actions: boolean) => ({ tray, notices, actions, session: 'x11' as const });

describe('a Linux desktop in Settings', () => {
  it('says nothing off Linux or where notices come with their keys', () => {
    expect(noticesLine(undefined)).toBe('');
    expect(noticesLine(d(true, true, true))).toBe('');
    expect(noticesLine(d(false, true, true))).toBe('');
  });
  it('says when there are no notices, or notices without keys', () => {
    expect(noticesLine(d(true, false, false))).toBe(WLX.noNotices);
    expect(noticesLine(d(true, true, false))).toBe(WLX.noKeys);
  });
  it('words the choices for a desktop with no tray without the tray', () => {
    for (const t of [WLX.keepRunning, WLX.keepRunningText, WLX.loginText]) expect(t).not.toMatch(/in the tray|from the tray/);
  });
});
