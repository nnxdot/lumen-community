// Round 9, lane reply: what a reply can show (THREAD-01, 13, 16, 17). The readers: Markdown's new blocks, the strict
// SVG reader and writer, TeX to MathML, Mermaid flowcharts and their layout, charts, and the mock's picture read.
import { describe, expect, it } from 'vitest';
import { MdStream, parseWhole, inline, block, cells, type Block } from '../src/lib/markdown/parse';
import { Arrive } from '../src/lib/markdown/arrive';
import { cleanSvg, readXml } from '../src/lib/media/svg';
import { texToMathml, MATHML_TAGS, MATHML_ATTRS, type MNode } from '../src/lib/markdown/math';
import { layout, mermaid } from '../src/lib/markdown/mermaid';
import { problem, readVisual, ticks } from '../src/lib/markdown/visual';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { REPLY_METHODS } from '../src/lib/protocol/schema-reply';
import { check } from '../src/lib/protocol/schema';

const one = (t: string) => parseWhole(t)[0] as Block;

describe('Markdown: what a reply can show', () => {
  it('reads a table with its alignment, and an escaped pipe inside code is not a cell', () => {
    // Round 17, lane markdown: as GitHub reads it, a pipe splits cells even inside code unless it is escaped.
    const b = one('| Name | Size | Note |\n|:-----|-----:|:----:|\n| a.ts | 1,204 | `a \\| b` |\n| b.ts | 9 |');
    expect(b.t).toBe('table');
    if (b.t !== 'table') return;
    expect(b.align).toEqual(['l', 'r', 'c']);
    expect(b.head.length).toBe(3);
    expect(b.rows.length).toBe(2);
    expect(b.rows[0][2]).toEqual([{ t: 'code', v: 'a | b' }]);
    // A short row is filled to the head's width.
    expect(b.rows[1].length).toBe(3);
    expect(cells('| x \\| y | z |')).toEqual(['x \\| y', 'z']);
  });
  it('reads rows of pipes with no line under the head, as the current Lumen does', () => {
    expect(one('| a | b |\n| 1 | 2 |').t).toBe('table');
    expect(one('a | b\nnot a table').t).toBe('p');
  });
  it('reads task lists and nested lists', () => {
    const b = one('- [x] Wrote the test\n- [ ] Run it\n  - on Windows\n  - on a Mac\n    1. first\n- Plain');
    expect(b.t).toBe('ul');
    if (b.t !== 'ul') return;
    expect(b.items.map((i) => i.check)).toEqual([true, false, undefined]);
    expect(b.items[1].sub?.items.length).toBe(2);
    expect(b.items[1].sub?.items[1].sub?.ordered).toBe(true);
    const o = one('3. three\n4. four');
    expect(o.t === 'ol' && o.start).toBe(3);
  });
  it('reads callouts, struck words and links in angle brackets', () => {
    const b = one('> [!WARNING]\n> This deletes the build folder.');
    expect(b.t === 'quote' && b.call).toBe('warning');
    expect(b.t === 'quote' && b.c).toEqual([{ t: 'text', v: 'This deletes the build folder.' }]);
    expect(one('> [!note] Inline words').t === 'quote' && (one('> [!note] Inline words') as { call?: string }).call).toBe('note');
    expect(inline('~~old~~ new')[0]).toEqual({ t: 'del', c: [{ t: 'text', v: 'old' }] });
    expect(inline('see <https://example.com/a b>').some((x) => x.t === 'link' && x.href.includes(' '))).toBe(false);
    expect(inline('see <https://example.com/a>')[1]).toMatchObject({ t: 'link', href: 'https://example.com/a' });
  });
  it('reads pictures: a paragraph of only pictures is a block of them, one in words stays in the words', () => {
    const b = one('![The login page](out/login.png) ![flow](<out/my flow.png> "Flow")');
    expect(b.t).toBe('pics');
    expect(b.t === 'pics' && b.items).toEqual([{ src: 'out/login.png', alt: 'The login page' }, { src: 'out/my flow.png', alt: 'flow', title: 'Flow' }]);
    const p = one('Before ![x](a.png) after');
    expect(p.t === 'p' && p.c.map((x) => x.t)).toEqual(['text', 'img', 'text']);
    // A picture's address is only data: a script address is never a link, and is shown as words would be.
    expect(one('![x](javascript:alert(1))').t).toBe('pics');
  });
  it('reads math: display blocks, fences and inline, and leaves prices alone', () => {
    expect(one('$$\\frac{a}{b}$$').t).toBe('math');
    expect(one('\\[ x^2 \\]').t === 'math' && (one('\\[ x^2 \\]') as { v: string }).v).toBe('x^2');
    expect(one('```latex\n\\sum_i x_i\n```').t).toBe('math');
    expect(inline('the cost $x^2$ grows')[1]).toEqual({ t: 'math', v: 'x^2' });
    expect(inline('it costs $5 or $10').every((x) => x.t === 'text')).toBe(true);
    expect(inline('$a$ and $b$').every((x) => x.t === 'text')).toBe(true);
    expect(inline('so $$E=mc^2$$ holds')[1]).toEqual({ t: 'math', v: 'E=mc^2', display: true });
    expect(inline('escaped \\$x^2\\$').every((x) => x.t === 'text')).toBe(true);
  });
  it('keeps a table whole while it streams, and closed blocks keep their objects', () => {
    const s = new MdStream();
    const head = 'Intro.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n';
    const a = s.update(head);
    expect(a.map((x) => x.t)).toEqual(['p', 'table']);
    const b = s.update(head + '| 3 | 4 |\n\nAfter.');
    expect(b[0]).toBe(a[0]);
    expect(b[1].t === 'table' && b[1].rows.length).toBe(2);
  });
  it('fades the words of a nested list as they arrive, in place', () => {
    const s = new MdStream();
    const ar = new Arrive();
    ar.view(s.update('- one\n  - two'), false);
    const v = ar.view(s.update('- one\n  - two three'), false);
    const last = v[v.length - 1];
    expect(last.t === 'ul' && last.items[0].sub?.items[0].c.some((x) => (x as { t: string }).t === 'arr')).toBe(true);
  });
  it('a long table is cut, and says how many rows were left out', () => {
    const rows = Array.from({ length: 2100 }, (_, i) => `| ${i} | x |`).join('\n');
    const b = block('| n | v |\n|---|---|\n' + rows);
    expect(b.t === 'table' && b.rows.length).toBe(2001);
  });
});

describe('the strict SVG reader and writer', () => {
  const svg = (body: string, attrs = '') => `<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"${attrs}>${body}</svg>`;
  it('keeps shapes, gradients and text, written anew', () => {
    const c = cleanSvg(svg('<defs><linearGradient id="g"><stop offset="0" stop-color="#fff"/></linearGradient></defs><rect width="5" height="5" fill="url(#g)" style="stroke: red; stroke-width: 2"/><text x="1" y="2">Hi &amp; bye</text>'))!;
    expect(c.svg).toMatch(/<rect width="5" height="5"( (fill="url\(#g\)"|stroke="red"|stroke-width="2")){3}\/>/);
    expect(c.svg).toContain('<text x="1" y="2">Hi &amp; bye</text>');
    expect(c.width).toBe(10);
  });
  it('drops every script, event, link, picture, foreign object and animation', () => {
    const c = cleanSvg(
      svg(
        '<script>alert(1)</script><a href="javascript:alert(2)"><rect width="1" height="1"/></a><image href="https://x.test/a.png"/><foreignObject><div xmlns="http://www.w3.org/1999/xhtml">x</div></foreignObject><animate attributeName="x" to="1"/><set attributeName="href" to="javascript:alert(3)"/><rect width="2" height="2" onclick="alert(4)" fill="url(https://x.test/#a)"/><use href="https://x.test/b.svg#x"/>',
        ' onload="alert(5)"',
      ),
    )!;
    for (const bad of ['script', 'alert', 'javascript', 'https:', 'image', 'foreignObject', 'animate', '<set', 'onclick', 'onload', '<a', '<use']) expect(c.svg, bad).not.toContain(bad);
    expect(c.notes).toEqual(expect.arrayContaining(['links', 'pictures inside it']));
  });
  it('reads a style sheet\'s plain rules as attributes, and nothing else of it', () => {
    const c = cleanSvg(svg('<style>@import url(https://x.test/a.css); .a { fill: #f00; behavior: url(x.htc) } rect { stroke: blue }</style><rect class="a" width="1" height="1"/>'))!;
    expect(c.svg).toContain('fill="#f00"');
    expect(c.svg).toContain('stroke="blue"');
    expect(c.svg).not.toMatch(/import|behavior|style/);
  });
  it('refuses a DTD, an entity, two roots, a loop of uses and a file too big', () => {
    expect(cleanSvg('<!DOCTYPE svg [<!ENTITY x "y">]>' + svg('<text>&x;</text>'))).toBeNull();
    expect(cleanSvg(svg('<text>&nbsp;</text>'))).toBeNull();
    expect(cleanSvg(svg('') + svg(''))).toBeNull();
    expect(cleanSvg(svg('<g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g>'))).toBeNull();
    expect(cleanSvg('<html><body>not an svg</body></html>')).toBeNull();
    expect(cleanSvg(svg('<g>'.repeat(80) + '</g>'.repeat(80)))).toBeNull();
    expect(readXml(svg('<rect x="&#60;script&#62;"/>'))).not.toBeNull();
    // A billion laughs by uses: each layer ten times the last.
    let b = '<rect id="l0" width="1" height="1"/>';
    for (let i = 1; i < 9; i++) b += `<g id="l${i}">${Array.from({ length: 10 }, () => `<use href="#l${i - 1}"/>`).join('')}</g>`;
    expect(cleanSvg(svg(`<defs>${b}</defs><use href="#l8"/>`))).toBeNull();
  });
  it('an element clipped by a clip it cannot write is left out whole, never drawn bare', () => {
    const c = cleanSvg(svg('<rect width="9" height="9" fill="black" clip-path="url(#none)"/><rect width="1" height="1"/>'))!;
    expect(c.svg).not.toContain('fill="black"');
    expect(c.notes).toContain('a part its author clipped');
    const ok = cleanSvg(svg('<clipPath id="c"><rect width="1" height="1"/></clipPath><rect width="9" height="9" clip-path="url(#c)"/>'))!;
    expect(ok.svg).toContain('clip-path="url(#c)"');
  });
  it('values are parsed, never copied: a bad number or path is left out', () => {
    const c = cleanSvg(svg('<rect width="1;x" height="2"/><path d="M0 0 L1 1 url(x)"/><circle r="3" transform="rotate(45) translate(1,2)"/>'))!;
    expect(c.svg).toContain('<rect height="2"/>');
    expect(c.svg).toContain('<path/>');
    expect(c.svg).toContain('transform="rotate(45) translate(1,2)"');
  });
});

describe('TeX to MathML', () => {
  const tags = (n: MNode | string, out = new Set<string>()): Set<string> => {
    if (typeof n === 'string') return out;
    out.add(n.tag);
    for (const k of n.kids) tags(k, out);
    return out;
  };
  const text = (n: MNode | string): string => (typeof n === 'string' ? n : n.kids.map(text).join(''));
  it('sets fractions, roots, scripts, sums with limits and matrices', () => {
    const m = texToMathml('\\frac{a+b}{\\sqrt[3]{x}} + \\sum_{i=1}^{n} x_i^2 + \\begin{pmatrix}1 & 0\\\\0 & 1\\end{pmatrix}', true)!;
    expect([...tags(m)]).toEqual(expect.arrayContaining(['math', 'mfrac', 'mroot', 'munderover', 'msubsup', 'mtable', 'mtr', 'mtd']));
    expect(m.attrs?.display).toBe('block');
    expect(text(m)).toContain('∑');
    const inl = texToMathml('\\sum_{i}x', false)!;
    expect(tags(inl).has('msub')).toBe(true);
  });
  it('knows Greek, operators, functions and the faces', () => {
    const m = texToMathml('\\alpha \\leq \\sin\\theta, \\mathbb{R}^n \\to \\mathcal{L}', false)!;
    expect(text(m)).toContain('α');
    expect(text(m)).toContain('≤');
    expect(text(m)).toContain('sin');
    expect(text(m)).toContain('ℝ');
    expect(text(m)).toContain('ℒ');
  });
  it('makes only the elements and attributes on its lists, and an unknown command is shown as written', () => {
    const m = texToMathml('\\href{javascript:alert(1)}{x} \\unknown <script>', false)!;
    for (const t of tags(m)) expect(MATHML_TAGS.has(t), t).toBe(true);
    const walk = (n: MNode | string) => {
      if (typeof n === 'string') return;
      for (const k of Object.keys(n.attrs ?? {})) expect(MATHML_ATTRS.has(k), k).toBe(true);
      n.kids.forEach(walk);
    };
    walk(m);
    expect(text(m)).toContain('\\href');
  });
  it('gives up past its limits, never hangs', () => {
    expect(texToMathml('{'.repeat(500) + 'x' + '}'.repeat(500), false)).toBeNull();
    expect(texToMathml('x'.repeat(7000), false)).toBeNull();
    expect(texToMathml('\\frac', false)).not.toBeNull();
    expect(texToMathml('\\frac{1}{', true)).toBeNull();
    expect(texToMathml('\\left( x', false)).not.toBeNull();
    expect(texToMathml('\\end{x} y \\right)', false)).not.toBeNull();
  });
});

describe('Mermaid flowcharts and charts', () => {
  it('reads nodes, shapes, labels, chains and & lists', () => {
    const g = mermaid('flowchart LR\n  A[Start] --> B{Signed in?}\n  B -->|yes| C(Home)\n  B -- no --> D((Sign in))\n  C & D --> E\n  click A callback\n  style A fill:#f00')!;
    expect(g.dir).toBe('LR');
    expect(g.nodes.map((n) => [n.id, n.shape])).toEqual([['A', 'box'], ['B', 'diamond'], ['C', 'round'], ['D', 'circle'], ['E', 'box']]);
    expect(g.edges.find((e) => e.to === 'C')?.label).toBe('yes');
    expect(g.edges.find((e) => e.to === 'D')?.label).toBe('no');
    expect(g.edges.filter((e) => e.to === 'E').length).toBe(2);
    const at = layout(g);
    expect(at.get('A')!.layer).toBe(0);
    expect(at.get('E')!.layer).toBe(3);
    expect(mermaid('sequenceDiagram\nA->>B: hi')).toBeNull();
  });
  it('lays out a loop and a deep chain without overflowing', () => {
    const loop = mermaid('graph TD\nA-->B\nB-->A')!;
    expect(layout(loop).size).toBe(2);
    const deep = mermaid('graph TD\n' + Array.from({ length: 299 }, (_, i) => `n${i}-->n${i + 1}`).join('\n'))!;
    expect(layout(deep).get('n299')!.layer).toBe(299);
  });
  it('reads a chart, its data inside `data` too, and says why one cannot be drawn', () => {
    const s = readVisual('{"type":"bar","title":"Tests","data":[{"label":"Mac","value":120,"series":"pass"},{"label":"Mac","value":"3","series":"fail"}]}')!;
    expect(s.points.map((p) => p.value)).toEqual([120, 3]);
    const g = readVisual('{"type":"graph","data":{"nodes":[{"id":"a","label":"A"}],"edges":[{"source":"a","target":"b"}]}}')!;
    expect(g.edges).toEqual([{ from: 'a', to: 'b' }]);
    expect(problem(readVisual('{"type":"map","data":[{"label":"x"}]}')!)).toBe('places');
    expect(problem(readVisual('{"type":"line","data":[]}')!)).toBe('nothing');
    expect(readVisual('{"type":"bar","data":[')).toBeNull();
    expect(readVisual('{"type":"script"}')).toBeNull();
    expect(ticks(0, 97)).toEqual([0, 25, 50, 75, 100]);
  });
});

describe("the mock's picture read", () => {
  it('reads a made-up picture in pieces, and refuses outside the folders as the engine does', async () => {
    const m = new MockEngine(world('demo'), { still: true, speed: 0 });
    await m.call('hello', { token: 'test', client: { name: 'test', version: '0' } });
    const r = await m.call('thread.file', { threadId: 't-undo', path: './out/logo.svg', from: 0, limit: 64 });
    expect(check(REPLY_METHODS['thread.file']!.reply, r, true)).toEqual([]);
    expect(r.mime).toBe('image/svg+xml');
    expect(atob(r.data).length).toBe(64);
    await expect(m.call('thread.file', { threadId: 't-undo', path: '../../etc/passwd.png', from: 0, limit: 64 })).rejects.toThrow(/inside the thread/);
    await expect(m.call('thread.file', { threadId: 't-undo', path: '/etc/x.png', from: 0, limit: 64 })).rejects.toThrow(/inside the thread/);
    await expect(m.call('thread.file', { threadId: 't-undo', path: 'notes.png', from: 0, limit: 64 })).rejects.toThrow(/not a picture/);
  });
});

describe('3D model readers', () => {
  it('reads OBJ, text and binary STL, text and binary PLY, and refuses what is not one', async () => {
    const { readModel } = await import('../src/lib/markdown/model');
    const enc = (s: string) => new TextEncoder().encode(s);
    expect(readModel('a.obj', enc('v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n'))?.faces).toBe(2);
    expect(readModel('a.stl', enc('solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid'))?.faces).toBe(1);
    const bin = new Uint8Array(84 + 50 * 2);
    const dv = new DataView(bin.buffer);
    dv.setUint32(80, 2, true);
    for (let f = 0; f < 2; f++) for (let k = 0; k < 9; k++) dv.setFloat32(84 + f * 50 + 12 + k * 4, k + f, true);
    expect(readModel('b.stl', bin)?.faces).toBe(2);
    expect(readModel('c.ply', enc('ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n0 0 0\n1 0 0\n0 1 0\n3 0 1 2\n'))?.faces).toBe(1);
    const head = enc('ply\nformat binary_little_endian 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n');
    const body = new Uint8Array(36 + 1 + 12);
    const bv = new DataView(body.buffer);
    [0, 0, 0, 1, 0, 0, 0, 1, 0].forEach((v, i) => bv.setFloat32(i * 4, v, true));
    bv.setUint8(36, 3);
    [0, 1, 2].forEach((v, i) => bv.setInt32(37 + i * 4, v, true));
    const ply = new Uint8Array(head.length + body.length);
    ply.set(head);
    ply.set(body, head.length);
    expect(readModel('d.ply', ply)?.faces).toBe(1);
    expect(readModel('e.obj', enc('v 0 0 0\nf 1 2 3\n'))).toBeNull();
    expect(readModel('f.stl', enc('not a model'))).toBeNull();
    expect(readModel('g.glb', enc('glTF'))).toBeNull();
  });
});
