import { describe, expect, it } from 'vitest';
import { LONG, MdStream, block, inline, linkPath, parseWhole, type Inline } from '../src/lib/markdown/parse';
import MarkdownIt from 'markdown-it';
import { html, norm } from './md-html';

describe('Markdown', () => {
  it('reads the blocks an agent writes', () => {
    const b = parseWhole('# Title\n\nA **bold** and *em* `code` [link](https://example.com).\n\n- one\n- two\n\n1. first\n2. second\n\n> quoted\n\n```ts\nconst x = 1;\n\nconst y = 2;\n```\n\n---');
    expect(b.map((x) => x.t)).toEqual(['h', 'p', 'ul', 'ol', 'quote', 'code', 'hr']);
    const code = b[5];
    expect(code.t === 'code' && code.v).toBe('const x = 1;\n\nconst y = 2;');
  });
  it('never makes a link that is not http or https', () => {
    expect(inline('[x](javascript:alert(1))').some((i) => i.t === 'link')).toBe(false);
    expect(inline('see https://example.com/a.').find((i) => i.t === 'link')).toMatchObject({ href: 'https://example.com/a' });
  });
  it('keeps closed blocks as the same objects while a reply streams', () => {
    const s = new MdStream();
    const text = 'First paragraph.\n\nSecond paragraph is still';
    const a = s.update(text);
    const b = s.update(text + ' being written');
    expect(b[0]).toBe(a[0]);
    expect(b[1]).not.toBe(a[1]);
    const c = s.update(text + ' being written.\n\nThird.');
    expect(c[0]).toBe(a[0]);
    expect(c.length).toBe(3);
  });
  it('holds a code fence open across blank lines until it closes', () => {
    const s = new MdStream();
    let r = s.update('```\nline one\n\nline two');
    expect(r.length).toBe(1);
    r = s.update('```\nline one\n\nline two\n```\n\nAfter.');
    expect(r.map((x) => x.t)).toEqual(['code', 'p']);
  });
  it('starts over when the text is not a continuation', () => {
    const s = new MdStream();
    s.update('One.\n\nTwo.');
    expect(s.update('Other.').length).toBe(1);
  });
  it('reads a block once per call', () => {
    expect(block('plain').t).toBe('p');
  });
  // Round 17, lane markdown: the reader is markdown-it now, so random text is read as markdown-it reads it (the
  // character-at-a-time reader this compared with is gone): Lumen's tree, written back, is markdown-it's own page.
  // Tildes are left out: Lumen reads GitHub's one-tilde strikethrough, which markdown-it doesn't.
  it('reads random text as markdown-it does', () => {
    const ref = new MarkdownIt('default', { html: true, linkify: true });
    ref.validateLink = () => true;
    ref.normalizeLink = (u: string) => u;
    let seed = 7;
    const rnd = () => ((seed = (seed * 1103515245 + 12345) % 2 ** 31) / 2 ** 31);
    const alphabet = ['a', 'b', ' ', '  ', '*', '**', '_', '`', '``', '\\', '\n', '[', '](', ')', 'https://x.dev/a', 'http://', '.'];
    for (let n = 0; n < 4000; n++) {
      let t = '';
      const len = 1 + Math.floor(rnd() * 24);
      for (let k = 0; k < len; k++) t += alphabet[Math.floor(rnd() * alphabet.length)];
      // A link with no words is drawn with its target as its words (on purpose: an empty link can't be seen or pressed).
      if (t.includes('[](')) continue;
      const want = ref.renderInline(t).replace(/<s>/g, '<del>').replace(/<\/s>/g, '</del>').replace(/<br>\n?/g, '<br />');
      // Addresses are compared as words (the writer spells them as the spec does; markdown-it here keeps them raw).
      const bare = (h: string) => norm(h).replace(/ href="[^"]*"/g, '');
      expect(bare(html([{ id: 0, t: 'p', c: inline(t) }])), JSON.stringify(t)).toBe(bare(`<p>${want}</p>`.replace(/<br \/>/g, '<br />\n')));
    }
  });
  it('cuts a paragraph that never ends into pieces, the same streamed and read whole', () => {
    const words = Array.from({ length: 30_000 }, (_, i) => `piece${i}`).join(' ');
    const s = new MdStream();
    let first: unknown;
    let b = s.update(words.slice(0, 1000));
    for (let at = 1000; at < words.length; at += 997) {
      b = s.update(words.slice(0, at));
      first ??= b.length > 1 ? b[0] : undefined;
    }
    b = s.update(words);
    expect(b.length).toBeGreaterThan(words.length / (LONG + 20));
    // A piece once closed keeps its object; the pieces read as the whole text, in order.
    expect(b[0]).toBe(first);
    const text = (x: (typeof b)[number]) => (x.t === 'p' ? x.c.map((i: Inline) => (i.t === 'text' ? i.v : '')).join('') : '');
    expect(b.map(text).join('')).toBe(words);
    for (const x of b) if (x.t === 'p') expect(text(x).length).toBeLessThan(LONG + 20);
    expect(b.every((x, i) => x.t === 'p' && (i === 0 || x.cont) && (i === b.length - 1 || x.cut))).toBe(true);
    // Read whole (as when the reply has finished), it is cut in the same places.
    expect(parseWhole(words).map(text)).toEqual(b.map(text));
    // A piece that begins with what would start a list or a heading is still part of the paragraph.
    const odd = 'x'.repeat(LONG) + ' - not a list ' + '# not a heading '.repeat(400);
    expect(parseWhole(odd).every((x) => x.t === 'p')).toBe(true);
  });
  it('leaves a long paragraph with line breaks or a code fence whole', () => {
    const fence = '```\n' + 'code '.repeat(2000) + '\n```';
    expect(parseWhole(fence).map((x) => x.t)).toEqual(['code']);
  });
});
