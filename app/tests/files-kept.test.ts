// Round 24 (item 5): a file's draft and the phone's Files page are kept in this device's storage, so a restarted or
// killed app brings her back to the file with her text: what is kept, what is let go, and what is never trusted.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { BYTES, DRAFTS, FRESH, KEPT, WEEK, dropDraft, keepDraft, keepOpen, keptDrafts, keptOpen, readKept, resetKept, trimKept } from '../src/lib/screens/files/kept';
import type { FileRead } from '../src/lib/protocol/types';

const store = new Map<string, string>();
const ls = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
};
const base = (text: string, version = 'v1'): FileRead => ({ kind: 'text', text, size: text.length, version, path: '/p/CLAUDE.md', editable: true });

beforeEach(() => {
  store.clear();
  vi.stubGlobal('localStorage', ls);
  vi.useFakeTimers();
  resetKept();
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('kept drafts', () => {
  it('keeps a draft that differs from its file, a moment after the typing, and reads it back after a restart', () => {
    keepDraft('t1\nCLAUDE.md', { base: base('old'), text: 'old and new' });
    expect(store.has(KEPT)).toBe(false);
    vi.advanceTimersByTime(400);
    expect(JSON.parse(store.get(KEPT)!).drafts['t1\nCLAUDE.md'].text).toBe('old and new');
    resetKept();
    expect(keptDrafts()).toEqual([['t1\nCLAUDE.md', { base: base('old'), text: 'old and new' }]]);
  });
  it('keeps nothing for an edit that only began, and lets go of one typed back to the file', () => {
    keepDraft('t1\na.md', { base: base('same'), text: 'same' });
    vi.advanceTimersByTime(400);
    expect(store.has(KEPT)).toBe(false);
    keepDraft('t1\na.md', { base: base('same'), text: 'changed' });
    keepDraft('t1\na.md', { base: base('same'), text: 'same' });
    vi.advanceTimersByTime(400);
    expect(store.has(KEPT)).toBe(false);
  });
  it('drops a draft at once on Save or Cancel', () => {
    keepDraft('t1\na.md', { base: null, text: '# new' });
    vi.advanceTimersByTime(400);
    expect(store.has(KEPT)).toBe(true);
    dropDraft('t1\na.md');
    expect(store.has(KEPT)).toBe(false);
  });
  it('keeps the newest drafts that fit, and lets a week-old one go', () => {
    const k = { v: 1 as const, open: null, drafts: {} as Record<string, { base: FileRead | null; text: string; at: number }> };
    for (let i = 0; i < DRAFTS + 5; i++) k.drafts[`t\n${i}.md`] = { base: null, text: 'x', at: 1000 + i };
    const t = trimKept(k);
    expect(Object.keys(t.drafts)).toHaveLength(DRAFTS);
    expect(t.drafts[`t\n${DRAFTS + 4}.md`]).toBeTruthy();
    expect(t.drafts['t\n0.md']).toBeUndefined();
    const big = trimKept({ v: 1, open: null, drafts: { 'a\nb': { base: null, text: 'y'.repeat(BYTES + 1), at: 5 }, 'a\nc': { base: null, text: 'z', at: 4 } } });
    expect(Object.keys(big.drafts)).toEqual(['a\nc']);
    const now = 10 * WEEK;
    const old = readKept(JSON.stringify({ drafts: { 'a\nb': { base: null, text: 'q', at: now - WEEK - 1 }, 'a\nc': { base: null, text: 'r', at: now - 1 } } }), now);
    expect(Object.keys(old.drafts)).toEqual(['a\nc']);
  });
  it('never trusts what it cannot read', () => {
    expect(readKept('not json').drafts).toEqual({});
    expect(readKept('[1,2]').drafts).toEqual({});
    const r = readKept(JSON.stringify({ drafts: { nokey: { base: null, text: 'a', at: Date.now() }, 'a\nb': { base: { kind: 'text' }, text: 'a', at: Date.now() }, 'a\nc': { base: null, text: 5, at: 1 } }, open: { page: 5 } }));
    expect(r.drafts).toEqual({});
    expect(r.open).toBeNull();
  });
});

describe('the Files page kept', () => {
  it('comes back with a draft in its file, however long ago', () => {
    keepDraft('t1\nCLAUDE.md', { base: base('old'), text: 'new' });
    keepOpen('t1', 'CLAUDE.md');
    vi.advanceTimersByTime(FRESH * 6);
    resetKept();
    expect(keptOpen()).toMatchObject({ page: 't1', file: 'CLAUDE.md' });
  });
  it('comes back without a draft only when it showed a moment ago', () => {
    keepOpen('t1', 'README.md');
    resetKept();
    expect(keptOpen()).toMatchObject({ page: 't1', file: 'README.md' });
    expect(keptOpen(Date.now() + FRESH + 1)).toBeNull();
  });
  it('is forgotten once she leaves it', () => {
    keepOpen('t1', null);
    keepOpen(null, null);
    resetKept();
    expect(keptOpen()).toBeNull();
    expect(store.has(KEPT)).toBe(false);
  });
});
