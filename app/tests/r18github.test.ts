// Round 18 (github): a long README is cut into pieces only where nothing is lost.
import { describe, expect, it } from 'vitest';
import { pieces } from '../src/lib/screens/git/gh-pieces';

const sect = (i: number) => [`## Section ${i}`, '', ...Array.from({ length: 30 }, (_, j) => `Line ${j} of ${i}.`), ''].join('\n');

describe('gh-pieces', () => {
  it('cuts a long README before its headings, and puts it back whole', () => {
    const md = Array.from({ length: 20 }, (_, i) => sect(i)).join('\n');
    const ps = pieces(md, 60);
    expect(ps.length).toBeGreaterThan(5);
    expect(ps.join('\n')).toBe(md);
    for (const p of ps.slice(1)) expect(p.startsWith('## Section')).toBe(true);
  });
  it('never cuts inside code', () => {
    const md = [sect(0), sect(1), '```sh', ...Array.from({ length: 80 }, (_, j) => (j === 40 ? '' : j === 41 ? '# not a heading' : `$ step ${j}`)), '```', '', sect(2)].join('\n');
    const ps = pieces(md, 20);
    expect(ps.join('\n')).toBe(md);
    expect(ps.some((p) => p.startsWith('# not a heading'))).toBe(false);
    for (const p of ps) expect((p.match(/^```/gm) ?? []).length % 2).toBe(0);
  });
  it('keeps a README with link definitions or footnotes whole', () => {
    const many = Array.from({ length: 20 }, (_, i) => sect(i)).join('\n');
    expect(pieces(`${many}\n[docs]: https://example.invalid/docs\n`, 60)).toHaveLength(1);
    expect(pieces(`${many}\n[^1]: A note.\n`, 60)).toHaveLength(1);
  });
  it('a short one is one piece', () => expect(pieces(sect(0))).toHaveLength(1));
});
