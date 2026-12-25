import { describe, expect, it } from 'vitest';
import { recentPages, newPage, stamp, pageName } from '../src/lib/preview/recent.svelte';
import { workingColour } from '../src/lib/theme/working-colour';

describe('Composer preview history', () => {
  const a = 'http://localhost:5173/walking-route?name=alice';
  const b = 'http://localhost:3000/';
  it('deduplicates, retains older pages, and supports old engines without noticed', () => {
    expect(recentPages()).toEqual([]);
    expect(recentPages({by:'agent',at:1,url:a})).toEqual([a]);
    expect(recentPages({by:'agent',at:2,url:b,noticed:[a,b,a]})).toEqual([b,a]);
    expect(recentPages({by:'person',at:3,noticed:[b,a]})).toEqual([b,a]);
  });
  it('tracks a new agent URL even if a manually selected page is showing', () => {
    expect(newPage({by:'person',at:3,url:b})).toBe('');
    expect(newPage({by:'person',at:4,url:b,noticed:[a,b]})).toBe(stamp(a));
    expect(newPage({by:'agent',at:5,url:b})).toBe(stamp(b));
  });
  it('does not use query text in captions or device preferences', () => {
    expect(pageName(a)).toBe('Walking route');
    expect(pageName(b)).toBe(':3000');
    expect(stamp(a)).not.toContain('alice');
  });
});

it('uses a distinct readable theme colour when work and stopped are identical', () => {
  const colors:Record<string,string> = {m1:'#555',work:'#555','acc-tx':'#555',ask:'#1459bb',askbg:'#fff',pop:'#fff'};
  expect(workingColour(k=>colors[k]??'')).toEqual(['ask','askbg']);
});
