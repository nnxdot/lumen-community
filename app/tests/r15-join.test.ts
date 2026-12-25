// Round 15 (lane join, docs/reports/R15-JOIN.md item 4): the project menu's count words agree with their number, and a
// phone's Updates promises no app store (a test build from the link has none).
import { describe, expect, it } from 'vitest';
import { WPK } from '../src/lib/places/words-pick';
import { WU } from '../src/lib/words-updates';

describe('round 15 join: small words', () => {
  it('a project row says 1 ask and 2 asks', () => {
    expect(WPK.asks(1)).toBe('1 ask');
    expect(WPK.asks(2)).toBe('2 asks');
    expect(WPK.asks(1200)).toMatch(/^1.200 asks$/);
  });
  it('several projects count by their number', () => {
    expect(WPK.several(1)).toBe('1 project');
    expect(WPK.several(3)).toBe('3 projects');
  });
  it("a phone's own app is updated on the phone, and no store is promised", () => {
    expect(WU.phoneOwn).toMatch(/Install a newer version of Lumen on the phone/);
    expect(WU.phoneOwn).not.toMatch(/store/i);
  });
});
