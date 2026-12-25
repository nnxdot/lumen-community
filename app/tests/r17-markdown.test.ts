// Round 17, lane visuals (Sam's picture 40, then "add all markdown support"): the shapes agents really write, each
// checked against what GitHub's Markdown draws for it. The reader makes objects (markdown/parse.ts), so each case says
// which blocks and which inline pieces GitHub would draw.
import { describe, expect, it } from 'vitest';
import { inline, linkPath, MdStream, parseWhole, entities, type Block, type Inline } from '../src/lib/markdown/parse';

const kinds = (t: string) => parseWhole(t).map((b) => (b.t === 'h' ? `h${b.level}` : b.t));
const flat = (xs: readonly Inline[]): string => xs.map((x) => ('v' in x ? x.v : x.t === 'br' ? '\n' : 'c' in x ? flat(x.c) : '')).join('');
const words = (b: Block) => ('c' in b ? flat(b.c) : '');
const pieces = (t: string) => inline(t).map((x) => x.t);

describe("her picture 40: an Antigravity reply", () => {
  const REPLY = `I built you **Bile & GeoCities** and saved it to Lumen's themes folder:

[bile-geocities.json](file:///C:~/AppData/Roaming/LumenNext/themes/bile-geocities.json)
[versions/bile-geocities.json](file:///C:~/AppData/Roaming/LumenNext/themes/versions/bile-geocities.json)
### Why it didn't flash onto your screen immediately
Lumen's live MCP \`theme\` tool isn't attached to this Antigravity session.`;
  const bs = parseWhole(REPLY);
  it('the heading is a heading, though no blank line is above or below it', () => {
    expect(bs.map((b) => b.t)).toEqual(['p', 'p', 'h', 'p']);
    expect(bs[2].t === 'h' && bs[2].level).toBe(3);
    expect(words(bs[2])).toBe("Why it didn't flash onto your screen immediately");
  });
  it('the file links are the path links, from the home folder; no raw brackets are left', () => {
    const p = bs[1];
    const paths = p.t === 'p' ? p.c.filter((x) => x.t === 'path') : [];
    expect(paths.map((x) => x.t === 'path' && [x.v, x.ref.path])).toEqual([
      ['bile-geocities.json', '~/AppData/Roaming/LumenNext/themes/bile-geocities.json'],
      ['versions/bile-geocities.json', '~/AppData/Roaming/LumenNext/themes/versions/bile-geocities.json'],
    ]);
    expect(words(p)).not.toMatch(/\]\(|\[/);
  });
});

describe('headings', () => {
  it('ATX at the start of any block, after a paragraph line or a list, and alone', () => {
    expect(kinds('Text\n## Two\nmore')).toEqual(['p', 'h2', 'p']);
    expect(kinds('- a\n- b\n### Next')).toEqual(['ul', 'h3']);
    expect(kinds('###')).toEqual(['h3']);
    expect(kinds('# One #')).toEqual(['h1']);
    expect(words(parseWhole('# One #')[0])).toBe('One');
    expect(kinds('###### Six')).toEqual(['h6']);
  });
  it('not a heading: no space after the marks, seven marks, an issue number, inside code', () => {
    expect(kinds('#hashtag')).toEqual(['p']);
    expect(kinds('####### seven')).toEqual(['p']);
    expect(kinds('#123 is fixed')).toEqual(['p']);
    expect(kinds('```\n# not\n```')).toEqual(['code']);
  });
  it('Setext: words underlined with = or -', () => {
    expect(kinds('Title\n=====')).toEqual(['h1']);
    expect(kinds('Title\n---')).toEqual(['h2']);
    expect(kinds('- item\n---')).not.toEqual(['h2']);
  });
});

describe('links', () => {
  const link = (t: string) => inline(t).find((x) => x.t === 'link' || x.t === 'path' || x.t === 'tip')!;
  it('web and mail open as links', () => {
    expect(link('[a](https://x.example/a)')).toMatchObject({ t: 'link', href: 'https://x.example/a' });
    expect(link('[mail](mailto:a@b.example)')).toMatchObject({ t: 'link', href: 'mailto:a@b.example' });
    expect(link('[t](<https://x.example/a b> "Title")')).toMatchObject({ t: 'link', href: 'https://x.example/a b' });
    expect(link('<https://x.example>')).toMatchObject({ t: 'link', href: 'https://x.example' });
    expect(link('<a@b.example>')).toMatchObject({ t: 'link', href: 'mailto:a@b.example' });
    expect(link('see https://x.example/a.')).toMatchObject({ t: 'link', href: 'https://x.example/a' });
    expect(link('see www.example.com/a')).toMatchObject({ t: 'link', href: 'https://www.example.com/a' });
  });
  it('a file, absolute, Windows or relative path is a path link', () => {
    const p = (t: string) => {
      const x = link(t);
      return x.t === 'path' ? x.ref.path : null;
    };
    expect(p('[a](file:///C:/Users/me/a.json)')).toBe('C:/Users/me/a.json');
    expect(p('[a](file:///home/me/a%20b.md)')).toBe('/home/me/a b.md');
    expect(p('[a](C:\\Users\\me\\a.json)')).toBe('C:\\Users\\me\\a.json');
    expect(p('[a](C:~/x/y.json)')).toBe('~/x/y.json');
    expect(p('[a](~/notes.md)')).toBe('~/notes.md');
    expect(p('[a](/etc/hosts)')).toBe('/etc/hosts');
    expect(p('[a](./README.md)')).toBe('./README.md');
    expect(p('[a](src/app.ts:12)')).toBe('src/app.ts');
    expect(linkPath('file://localhost/tmp/x.png')).toBe('/tmp/x.png');
  });
  it('anything else is its words with the target to point at, never raw brackets, never followed', () => {
    for (const t of ['[Installation](#installation)', '[x](ftp://a.example/f)', '[x](javascript:alert(1))', '[x](data:text/html,hi)']) {
      const x = link(t);
      expect(x.t, t).toBe('tip');
      expect(flat(inline(t)), t).not.toContain('](');
    }
    expect(inline('[x](javascript:alert(1))').some((i) => i.t === 'link')).toBe(false);
  });
  it('reference links with their definitions, wherever the definitions are', () => {
    const bs = parseWhole('See [the docs][d], [Docs] and [d][].\n\n[d]: https://docs.example "Docs"\n[docs]: ./docs/README.md');
    // Round 17, lane markdown: link definitions are drawn as nothing at all (no block of their own), as on GitHub.
    expect(bs.map((b) => b.t)).toEqual(['p']);
    const c = bs[0].t === 'p' ? bs[0].c : [];
    expect(c.filter((x) => x.t === 'link').map((x) => x.t === 'link' && x.href)).toEqual(['https://docs.example', 'https://docs.example']);
    expect(c.find((x) => x.t === 'path')).toMatchObject({ t: 'path', v: 'Docs' });
    expect(words(bs[0])).not.toContain('[');
  });
  it('an undefined reference stays its words', () => {
    expect(flat(parseWhole('[not defined] here')[0].t === 'p' ? (parseWhole('[not defined] here')[0] as { c: Inline[] }).c : [])).toBe('[not defined] here');
  });
});

describe('inline', () => {
  it('emphasis, strong, strikethrough, nested', () => {
    expect(pieces('**bold** *em* _em_ ~~gone~~ ~gone~')).toEqual(['strong', 'text', 'em', 'text', 'em', 'text', 'del', 'text', 'del']);
    const s = inline('**a *b* c**')[0];
    expect(s.t === 'strong' && s.c.map((x) => x.t)).toEqual(['text', 'em', 'text']);
    expect(pieces('snake_case_name')).toEqual(['text']);
    expect(pieces('~/Documents and ~/Desktop')).not.toContain('del');
  });
  it('code, hard breaks, escapes, entities', () => {
    expect(pieces('`a` and ``b ` c``')).toEqual(['code', 'text', 'code']);
    expect(pieces('one  \ntwo')).toEqual(['text', 'br', 'text']);
    expect(pieces('one\\\ntwo')).toEqual(['text', 'br', 'text']);
    expect(flat(inline('\\*not em\\* \\# \\[x\\]'))).toBe('*not em* # [x]');
    expect(entities('&amp; &lt;b&gt; &copy; &#169; &#xA9; &nbsp;|&bogus;')).toBe('& <b> © © © \u00a0|&bogus;');
    expect(flat(inline('Tom &amp; Jerry'))).toBe('Tom & Jerry');
    expect(flat(inline('`&amp;`'))).toBe('&amp;');
  });
  it('the HTML GitHub draws inline, drawn as Lumen elements; any other tag is its text', () => {
    expect(pieces('a<br>b<br/>c')).toEqual(['text', 'br', 'text', 'br', 'text']);
    expect(pieces('Press <kbd>Ctrl</kbd>+<kbd>K</kbd>')).toEqual(['text', 'kbd', 'text', 'kbd']);
    expect(pieces('H<sub>2</sub>O and x<sup>2</sup>')).toEqual(['text', 'sub', 'text', 'sup']);
    expect(flat(inline('<script>alert(1)</script> <img src=x onerror=y>'))).toBe('<script>alert(1)</script> <img src=x onerror=y>');
  });
  it('footnotes: the mark raised with its number, the note drawn small', () => {
    const bs = parseWhole('A claim.[^1] Another.[^n]\n\n[^1]: The source.\n[^n]: A second.');
    const c = bs[0].t === 'p' ? bs[0].c : [];
    expect(c.filter((x) => x.t === 'sup').map((x) => flat([x]))).toEqual(['1', '2']);
    expect(bs[1].t === 'fn' && bs[1].notes.map((n) => [n.n, flat(n.c)])).toEqual([[1, 'The source.'], [2, 'A second.']]);
    // Round 17, lane markdown: at the foot, each with its way back to its mark.
    expect(bs[1]).toMatchObject({ t: 'fn', foot: true });
    expect(bs[1].t === 'fn' && bs[1].notes.map((n) => n.backs)).toEqual([1, 1]);
    // Beside link definitions in one block; a note no mark names isn't drawn (as on GitHub).
    expect(parseWhole('See[^1].\n\n[docs]: https://x.example\n[^1]: A note.').map((b) => b.t)).toEqual(['p', 'fn']);
    expect(parseWhole('[docs]: https://x.example\n[^1]: A note.').map((b) => b.t)).toEqual([]);
  });
});

describe('blocks', () => {
  it('quotes, nested, with lists and code inside; and the alerts', () => {
    const q = parseWhole('> outer\n> > inner\n> - a list');
    expect(q[0].t === 'quote' && q[0].blocks?.map((b) => b.t)).toEqual(['p', 'quote', 'ul']);
    expect(parseWhole('> plain words')[0]).toMatchObject({ t: 'quote' });
    for (const a of ['NOTE', 'TIP', 'IMPORTANT', 'WARNING', 'CAUTION']) expect(parseWhole(`> [!${a}]\n> Words.`)[0]).toMatchObject({ t: 'quote', call: a.toLowerCase() });
  });
  it('lists: nested, any start, tight and loose, tasks', () => {
    const l = parseWhole('3. three\n4. four\n   - deep\n     - deeper')[0];
    expect(l).toMatchObject({ t: 'ol', start: 3 });
    expect(l.t === 'ol' && l.items[1].sub?.items[0].sub?.items[0].c.map((x) => 'v' in x && x.v)).toEqual(['deeper']);
    // Round 17, lane markdown: a blank line between items makes one loose list (CommonMark), not two lists.
    expect(kinds('- a\n\n- b')).toEqual(['ul']);
    expect(parseWhole('- a\n\n- b')[0]).toMatchObject({ t: 'ul', loose: true });
    expect(parseWhole('- a\n- b')[0]).not.toHaveProperty('loose');
    const t = parseWhole('- [x] done\n- [ ] not')[0];
    expect(t.t === 'ul' && t.items.map((i) => i.check)).toEqual([true, false]);
  });
  it('a code fence and a table inside a list item are blocks of the item, blank lines in the code kept', () => {
    const l = parseWhole('1. Install:\n   ```sh\n   npm i\n\n   npm test\n   ```\n2. Then the table:\n   | a | b |\n   |---|--:|\n   | 1 | 2 |\n3. Done')[0];
    expect(l.t).toBe('ol');
    if (l.t !== 'ol') return;
    expect(l.items.length).toBe(3);
    expect(l.items[0].more?.map((b) => b.t)).toEqual(['code']);
    expect(l.items[0].more?.[0]).toMatchObject({ t: 'code', lang: 'sh', v: 'npm i\n\nnpm test' });
    expect(l.items[1].more?.[0]).toMatchObject({ t: 'table', align: ['', 'r'] });
    expect(flat(l.items[2].c)).toBe('Done');
  });
  it('fenced code with its language, indented code, rules, tables with alignment', () => {
    expect(parseWhole('```ts title="x"\nlet a = 1\n```')[0]).toMatchObject({ t: 'code', lang: 'ts title="x"' });
    expect(parseWhole('~~~\nx\n~~~')[0]).toMatchObject({ t: 'code', v: 'x' });
    expect(parseWhole('    indented\n    code')[0]).toMatchObject({ t: 'code', v: 'indented\ncode' });
    expect(kinds('a\n\n---\n\nb\n\n***\n\n___')).toEqual(['p', 'hr', 'p', 'hr', 'hr']);
    expect(parseWhole('| l | c | r |\n|:--|:-:|--:|\n| 1 | 2 | 3 |')[0]).toMatchObject({ t: 'table', align: ['l', 'c', 'r'] });
  });
  it('a fence right under a paragraph line ends the paragraph', () => {
    expect(kinds('Run this:\n```sh\nls\n```')).toEqual(['p', 'code']);
  });
  it('<details> and <summary>: one block that folds, its summary the line that opens it, the tags not shown', () => {
    // Round 17, lane markdown: it folds, as on GitHub (lane visuals drew the summary bold and the words open).
    expect(kinds('<details>\n<summary>More</summary>\n\nHidden words.\n\n</details>')).toEqual(['details']);
    const d = parseWhole('<details>\n<summary>More</summary>\n\nHidden words.\n\n</details>\n\nAfter.');
    expect(d.map((b) => b.t)).toEqual(['details', 'p']);
    expect(d[0]).toMatchObject({ t: 'details', open: false, sum: [{ t: 'text', v: 'More' }] });
    expect(d[0].t === 'details' && d[0].blocks.map((b) => words(b))).toEqual(['Hidden words.']);
    expect(parseWhole('<details open><summary>x</summary>\n\n- a\n\n</details>')[0]).toMatchObject({ t: 'details', open: true });
  });
  it('pictures stay pictures (drawn through the engine and its rules)', () => {
    expect(kinds('![a shot](out/a.png)')).toEqual(['pics']);
    expect(pieces('inline ![logo](out/logo.svg) here')).toEqual(['text', 'img', 'text']);
  });
  it('streams to the same blocks a few characters at a time', () => {
    const text = 'Intro\n### Head\nwords [a](./a.md)\n- one\n  ```js\n  x\n\n  y\n  ```\n- two\n\n> > deep\n\nend';
    const s = new MdStream();
    for (let i = 0; i < text.length; i += 3) s.update(text.slice(0, i));
    const shape = (bs: Block[]) => bs.map((b) => b.t + (b.t === 'ul' ? b.items.length : ''));
    expect(shape(s.update(text + '\n\n'))).toEqual(shape(parseWhole(text)));
  });
});
