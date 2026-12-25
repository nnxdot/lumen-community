// Round 17, lane markdown: a hostile reply. What an agent (or a page it read) writes can't become markup, can't open
// anything but the web, mail and the thread's own paths, can't hide where a link goes, and can't freeze the window.
// The reader makes plain objects (markdown/parse.ts); Markdown.svelte draws only those, as elements, with no HTML.
import { describe, expect, it } from 'vitest';
import { MAX, MdStream, inline, parseWhole, type Block, type Inline } from '../src/lib/markdown/parse';

const INLINE = new Set(['text', 'code', 'strong', 'em', 'link', 'path', 'del', 'tip', 'kbd', 'sub', 'sup', 'img', 'math', 'br']);
const BLOCK = new Set(['p', 'h', 'ul', 'ol', 'quote', 'fn', 'code', 'table', 'pics', 'math', 'details', 'html', 'hr']);
/** Every piece of a tree, blocks and inline, depth first. */
function* all(bs: readonly Block[]): Generator<Block | Inline> {
  const inl = function* (xs: readonly Inline[]): Generator<Inline> {
    for (const x of xs) {
      yield x;
      if ('c' in x) yield* inl(x.c);
      if (x.t === 'path' && x.w) yield* inl(x.w);
    }
  };
  for (const b of bs) {
    yield b;
    if ('c' in b) yield* inl(b.c);
    if (b.t === 'h' || b.t === 'p') continue;
    if (b.t === 'ul' || b.t === 'ol') for (const it of b.items) { yield* inl(it.c); if (it.more) yield* all(it.more); if (it.sub) yield* all([{ id: 0, t: 'ul', start: 1, items: it.sub.items }]); }
    if (b.t === 'quote' && b.blocks) yield* all(b.blocks);
    if (b.t === 'details') { if (b.sum) yield* inl(b.sum); yield* all(b.blocks); }
    if (b.t === 'fn') for (const n of b.notes) { yield* inl(n.c); if (n.blocks) yield* all(n.blocks); }
    if (b.t === 'table') for (const r of [b.head, ...b.rows]) for (const c of r) yield* inl(c);
  }
}
const flat = (bs: readonly Block[]) => [...all(bs)].map((x) => (x.t === 'text' || x.t === 'html' || x.t === 'code' ? x.v : '')).join('');
/** The rules every tree keeps: known pieces only, links only to the web and mail. */
function safe(bs: readonly Block[]) {
  for (const x of all(bs)) {
    expect(x.t === 'text' || x.t === 'code' || x.t === 'br' || x.t === 'math' || x.t === 'img' || x.t === 'path' || x.t === 'tip' || x.t === 'link' || x.t === 'strong' || x.t === 'em' || x.t === 'del' || x.t === 'kbd' || x.t === 'sub' || x.t === 'sup' ? INLINE.has(x.t) : BLOCK.has(x.t), x.t).toBe(true);
    if (x.t === 'link' && x.href) expect(x.href, 'a link').toMatch(/^(https?:\/\/|mailto:)/i);
    if (x.t === 'path') expect(x.ref.path, 'a path').not.toMatch(/^[a-z][a-z0-9+.-]*:(?![\\/])/i);
  }
}

describe('a hostile reply', () => {
  it('1. HTML: only details, summary, kbd, sub, sup and br are drawn, with no attributes; the rest is its text', () => {
    const cases = [
      '<script>alert(1)</script>',
      'Hi <img src=x onerror=alert(1)> there',
      '<iframe src="https://evil.example"></iframe>',
      '<form action="https://evil.example"><input name=p></form>',
      '<svg onload=alert(1)><circle r=4 /></svg>',
      '<math><mi>x</mi></math>',
      '<a href="javascript:alert(1)">press</a>',
      '<div style="position:fixed;inset:0">cover</div>',
      'A <span style="color:red" onmouseover="x()">word</span>',
      '<style>body{display:none}</style>',
      '<object data="x.swf"></object><embed src="x">',
      '<base href="https://evil.example/">',
      '<meta http-equiv="refresh" content="0;url=https://evil.example">',
      '<link rel="stylesheet" href="https://evil.example/a.css">',
    ];
    for (const c of cases) {
      const bs = parseWhole(c);
      safe(bs);
      // Every tag is still there as words.
      for (const tag of c.match(/<[a-z][^>]*>/gi) ?? []) expect(flat(bs), c).toContain(tag);
    }
    // The drawn tags take no attributes: one written with them is its words.
    const k = inline('<kbd onclick="x()">K</kbd> <sub style="x">2</sub>');
    expect(k.some((x) => x.t === 'kbd' || x.t === 'sub')).toBe(false);
    // <details> keeps only whether it is open; its attributes are dropped.
    const d = parseWhole('<details open ontoggle="alert(1)" style="x">\n<summary onclick="y()">S</summary>\n\nIn.\n\n</details>');
    expect(d[0]).toMatchObject({ t: 'details', open: true, sum: [{ t: 'text', v: 'S' }] });
    expect(JSON.stringify(d)).not.toMatch(/ontoggle|onclick|style/);
  });
  it('2. a link opens only for http(s) and mail (and a path through its own link); no other scheme, however written', () => {
    const cases = [
      '[x](javascript:alert(1))',
      '[x](JaVaScRiPt:alert(1))',
      '[x](&#106;avascript:alert(1))',
      '[x](&#x6A;avascript&#58;alert(1))',
      '[x](java&#x09;script:alert(1))',
      '[x](<java script:alert(1)>)',
      '[x](<javascript\n:alert(1)>)',
      '[x](  javascript:alert(1)  )',
      '[x](data:text/html;base64,PHNjcmlwdD4=)',
      '[x](vbscript:msgbox(1))',
      '[x](blob:https://evil.example/1)',
      '[x](ftp://evil.example/f)',
      '<javascript:alert(1)>',
      '<data:text/html,hi>',
      '[x][r]\n\n[r]: javascript:alert(1)',
      '[x][r]\n\n[r]: <&#106;avascript:alert(1)>',
      '[x]\n\n[x]: vbscript:x',
      '![x](javascript:alert(1))',
      '[![x](a.png)](javascript:alert(1))',
    ];
    for (const c of cases) {
      const bs = parseWhole(c);
      safe(bs);
      expect([...all(bs)].some((x) => x.t === 'link'), c).toBe(false);
    }
    // The web, mail and paths still are.
    expect(inline('[a](HTTPS://x.example)')[0]).toMatchObject({ t: 'link', href: 'HTTPS://x.example' });
    expect(inline('[a](mailto:a@b.example)')[0]).toMatchObject({ t: 'link' });
    expect(inline('[a](~/notes.md)')[0]).toMatchObject({ t: 'path' });
  });
  it('3. a picture is only data here: its address goes to the picture drawer, which keeps its web and engine rules', () => {
    const bs = parseWhole('![shot](https://evil.example/a.png)');
    expect(bs[0]).toMatchObject({ t: 'pics', items: [{ src: 'https://evil.example/a.png', alt: 'shot' }] });
  });
  it('4. a link whose words name another host says where it really goes', () => {
    const to = (t: string) => (inline(t).find((x) => x.t === 'link') as { to?: string } | undefined)?.to;
    expect(to('[github.com/x](https://evil.example/a)')).toBe('evil.example');
    expect(to('[https://paypal.com/login](https://evil.example)')).toBe('evil.example');
    expect(to('[www.bank.com](https://evil.example)')).toBe('evil.example');
    expect(to('[paypal.com](https://paypal.com.evil.example)')).toBe('paypal.com.evil.example');
    // A look-alike letter (a Cyrillic а) is another host.
    expect(to('[аpple.com](https://apple.com)')).toBe('apple.com');
    // Words that aren't an address, or name the same host, say nothing more.
    expect(to('[the docs](https://evil.example)')).toBeUndefined();
    expect(to('[README.md](https://github.com/a/b/blob/main/README.md)')).toBeUndefined();
    expect(to('[github.com/a/b](https://github.com/a/b)')).toBeUndefined();
    expect(to('[www.github.com](https://github.com/)')).toBeUndefined();
    expect(to('https://evil.example/a')).toBeUndefined();
  });
  it('5. limits: too big, too deep and the hard cases for links and emphasis read quickly, the rest as written', () => {
    const cases: [string, string, (bs: Block[]) => void][] = [
      ['1.2 MB', 'words and **more** words\n\n'.repeat(48_000), (bs) => {
        expect(bs.at(-1)!.t).toBe('html');
        expect(flat(bs).length).toBeGreaterThan(MAX * 0.5);
      }],
      ['lists 200 deep', Array.from({ length: 200 }, (_, i) => ' '.repeat(i * 2) + '- item ' + i).join('\n'), (bs) => {
        let depth = 0;
        let l: Block | undefined = bs[0];
        while (l && (l.t === 'ul' || l.t === 'ol')) {
          depth++;
          const it: { sub?: { items: unknown[] }; more?: Block[] } = l.items[0];
          l = it.sub ? ({ t: 'ul', items: it.sub.items } as Block) : it.more?.[0];
        }
        expect(depth).toBeLessThanOrEqual(33);
        expect(flat(bs)).toContain('item 199');
      }],
      ['quotes 1,000 deep', '>'.repeat(1000) + ' deep', (bs) => {
        expect(flat(bs)).toContain('deep');
      }],
      ['50,000 stars', '*'.repeat(50_000) + 'a' + '*'.repeat(50_000), (bs) => {
        // Drawn no deeper than 32 (Svelte draws a piece inside a piece by calling itself).
        const deep = (xs: readonly Inline[]): number => Math.max(0, ...xs.map((x) => ('c' in x ? 1 + deep(x.c) : 0)));
        expect(bs[0].t === 'p' && deep(bs[0].c)).toBeLessThanOrEqual(33);
        expect(flat(bs)).toContain('a');
      }],
      ['20,000 open links', '[a]('.repeat(20_000), () => {}],
      ['50,000 brackets', '['.repeat(50_000) + 'x' + ']'.repeat(50_000), () => {}],
      ['emphasis runs', '*a **b _c '.repeat(20_000), () => {}],
      ['backticks', '`a ``b ```c '.repeat(20_000), () => {}],
      ['tags', '<a <b <c '.repeat(30_000), () => {}],
      ['references', Array.from({ length: 5000 }, (_, i) => `[r${i}]`).join(' ') + '\n\n' + Array.from({ length: 5000 }, (_, i) => `[r${i}]: https://x.example/${i}`).join('\n'), () => {}],
      ['a table 2,000 wide', '|' + 'a|'.repeat(2000) + '\n|' + '-|'.repeat(2000) + '\n|' + 'b|'.repeat(2000), (bs) => {
        expect(bs[0].t === 'table' && bs[0].head.length).toBeLessThanOrEqual(64);
      }],
    ];
    const times: string[] = [];
    for (const [name, text, check] of cases) {
      const t0 = performance.now();
      const bs = parseWhole(text);
      const ms = performance.now() - t0;
      times.push(`${name} ${ms.toFixed(0)} ms`);
      safe(bs);
      check(bs);
      expect(ms, name).toBeLessThan(2000);
    }
    // Streamed too: the deep list, a few hundred characters an event.
    const deep = cases[1][1];
    const s = new MdStream();
    const t0 = performance.now();
    for (let i = 0; i < deep.length; i += 300) s.update(deep.slice(0, i));
    s.update(deep);
    times.push(`lists 200 deep streamed ${(performance.now() - t0).toFixed(0)} ms`);
    console.log('hostile: ' + times.join('; '));
  });
});
