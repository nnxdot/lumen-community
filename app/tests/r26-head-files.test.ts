// Round 26, lane head, C2 (build 16 on the Fold: "a saved file reopens in Read mode after the app is killed"): how a
// file was left (its source shown, or open for typing) is kept across a restart, and the Files page she was on is as
// fresh as the moment the app left the screen, so a kill after a long while in a file still brings her back to it.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type * as Kept from '../src/lib/screens/files/kept';

const store = new Map<string, string>();
const ls = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
};
class Doc extends EventTarget {
  visibilityState: 'visible' | 'hidden' = 'visible';
}
let doc: Doc;
let K: typeof Kept;

beforeEach(async () => {
  store.clear();
  doc = new Doc();
  vi.stubGlobal('localStorage', ls);
  vi.stubGlobal('document', doc);
  vi.useFakeTimers();
  vi.resetModules();
  K = await import('../src/lib/screens/files/kept');
  K.resetKept();
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('how a file was left (C2)', () => {
  it('keeps its source shown, or open for typing, across a restart; Read is the default and is not written', () => {
    K.keepMode('t1\nREADME.md', 'source');
    K.keepMode('t1\nCLAUDE.md', 'edit');
    expect(store.has(K.KEPT)).toBe(true);
    K.resetKept();
    expect(K.keptMode('t1\nREADME.md')).toBe('source');
    expect(K.keptMode('t1\nCLAUDE.md')).toBe('edit');
    expect(K.keptMode('t1\nother.md')).toBeNull();
    K.keepMode('t1\nREADME.md', null);
    K.keepMode('t1\nCLAUDE.md', null);
    K.resetKept();
    expect(K.keptMode('t1\nREADME.md')).toBeNull();
    expect(store.has(K.KEPT)).toBe(false);
  });
  it('keeps the newest, lets a week-old one go, and never trusts what it cannot read', () => {
    for (let i = 0; i < K.MODES + 3; i++) {
      vi.advanceTimersByTime(1);
      K.keepMode(`t\n${i}.md`, 'source');
    }
    K.resetKept();
    expect(K.keptMode('t\n0.md')).toBeNull();
    expect(K.keptMode(`t\n${K.MODES + 2}.md`)).toBe('source');
    const now = 10 * K.WEEK;
    const r = K.readKept(JSON.stringify({ modes: { 'a\nb': { mode: 'source', at: now - K.WEEK - 1 }, 'a\nc': { mode: 'edit', at: now - 1 }, 'a\nd': { mode: 'look', at: now }, nokey: { mode: 'edit', at: now } } }), now);
    expect(r.modes).toEqual({ 'a\nc': { mode: 'edit', at: now - 1 } });
  });
  it('keeps a draft and its mode side by side: Save drops the draft, the mode stays as she leaves it', () => {
    K.keepDraft('t1\nCLAUDE.md', { base: null, text: '# mine' });
    K.keepMode('t1\nCLAUDE.md', 'edit');
    K.dropDraft('t1\nCLAUDE.md');
    K.resetKept();
    expect(K.keptDrafts()).toEqual([]);
    expect(K.keptMode('t1\nCLAUDE.md')).toBe('edit');
  });
});

describe('the Files page after a long while (C2)', () => {
  it('is brought up to date when the app leaves the screen, so a later kill still reopens it', () => {
    K.keepOpen('t1', 'README.md');
    vi.advanceTimersByTime(K.FRESH * 3);
    // Without leaving the screen it is too old to come back by itself.
    expect(K.keptOpen()).toBeNull();
    doc.visibilityState = 'hidden';
    doc.dispatchEvent(new Event('visibilitychange'));
    K.resetKept();
    expect(K.keptOpen()).toMatchObject({ page: 't1', file: 'README.md' });
  });
});
