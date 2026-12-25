// Round 17, lane visuals (Sam's picture 29): a visual an agent wrote as inline code is read as its block, a fence on
// the line after a paragraph ends the paragraph, and what is not a whole visual stays code. Drawn in the browser by
// checks/r17visuals.mjs.
import { describe, expect, it } from 'vitest';
import { inlineVisual, MdStream, parseWhole, type Block } from '../src/lib/markdown/parse';
import { readVisual, problem } from '../src/lib/markdown/visual';
import { R17, VISUAL_COUNT } from '../checks/r17scenes.mjs';

const visOf = (bs: Block[]) =>
  bs.flatMap((b) => (b.t === 'code' ? [{ lang: b.lang, v: b.v }] : b.t === 'p' ? (b.vis ?? []) : b.t === 'ul' || b.t === 'ol' ? b.items.flatMap((i) => i.vis ?? []) : []));

describe('inline visuals', () => {
  it('reads lumen-visual, lumen-chart and visual JSON that is whole, and mermaid with a diagram kind', () => {
    expect(inlineVisual('lumen-visual {"type":"bar","data":[]}')).toEqual({ lang: 'lumen-visual', v: '{"type":"bar","data":[]}' });
    expect(inlineVisual('lumen-chart  {"type":"pie"}')?.lang).toBe('lumen-chart');
    expect(inlineVisual('visual\n{"type":"line"}\n')?.v).toBe('{"type":"line"}');
    expect(inlineVisual('mermaid\nmindmap\n  root((Lumen))\n    Threads')).toEqual({ lang: 'mermaid', v: 'mindmap\n  root((Lumen))\n    Threads' });
    expect(inlineVisual('mermaid graph TD; A-->B; B-->C')).toEqual({ lang: 'mermaid', v: 'graph TD\nA-->B\nB-->C' });
  });
  it('leaves everything else as code', () => {
    for (const s of ['lumen-visual {"type": "line", "data": [}', 'visual {not json}', 'lumen-visual {"title":"no type"}', 'lumen-visual ["type"]', 'mermaid is a tool', 'visualize {"type":"bar"}', 'x lumen-visual {"type":"bar"}', '{"type":"bar"}'])
      expect(inlineVisual(s), s).toBeNull();
  });
  for (const form of ['inline', 'ticks', 'fenced'] as const)
    it(`draws every visual of her reply written ${form}, each after its label, in order`, () => {
      const bs = parseWhole(R17[form]);
      const vs = visOf(bs);
      expect(vs.length).toBe(VISUAL_COUNT);
      expect(vs.slice(0, -1).every((v) => v.lang === 'lumen-visual' && readVisual(v.v) && !problem(readVisual(v.v)!))).toBe(true);
      expect(vs.at(-1)!.lang).toBe('mermaid');
      // Round 17, lane markdown: a diagram written as a code span keeps its lines (a mindmap is read by its indents).
      if (form !== 'inline') expect(vs.at(-1)!.v).toContain('\n  root((Lumen))\n    Threads');
      // No JSON is left in the words.
      expect(JSON.stringify(bs.filter((b) => b.t === 'p').map((b) => b.t === 'p' && b.c))).not.toContain('"type\\"');
      // The labels stay as words.
      expect(bs.some((b) => b.t === 'p' && JSON.stringify(b.c).includes('Line chart'))).toBe(true);
    });
  it('reads the same while it streams, a few characters at a time', () => {
    for (const form of ['inline', 'ticks', 'fenced'] as const) {
      const s = new MdStream();
      const text = R17[form];
      for (let i = 0; i < text.length; i += 37) s.update(text.slice(0, i));
      expect(visOf(s.update(text + '\n\n')).map((v) => v.v)).toEqual(visOf(parseWhole(text)).map((v) => v.v));
    }
  });
  it('keeps bad JSON as code and draws one inside a list item under its words', () => {
    const bs = parseWhole(R17.edge);
    const p = bs[0];
    expect(p.t === 'p' && p.vis).toBeFalsy();
    expect(p.t === 'p' && p.c.filter((x) => x.t === 'code').length).toBe(4);
    const l = bs[1];
    expect(l.t === 'ul' && l.items[0].vis?.[0].lang).toBe('lumen-visual');
  });
  it('a fence ends the paragraph above it, but a list, a quote and an open ``` span keep theirs', () => {
    const a = parseWhole('Here:\n```js\nlet x = 1;\n```\nafter');
    expect(a.map((b) => b.t)).toEqual(['p', 'code', 'p']);
    expect(a[1].t === 'code' && a[1].v).toBe('let x = 1;');
    // Round 17, lane markdown: a fence at the margin ends a list or a quote above it, as on GitHub (CommonMark).
    expect(parseWhole('- one\n```\ncode\n```').map((b) => b.t)).toEqual(['ul', 'code']);
    expect(parseWhole('> quoted\n```\ncode\n```').map((b) => b.t)).toEqual(['quote', 'code']);
    // Indented under the item, it is the item's.
    expect(parseWhole('- one\n  ```\n  code\n  ```').map((b) => b.t)).toEqual(['ul']);
    expect(parseWhole('Label ```lumen-visual\n{"type":"bar","data":[{"label":"a","value":1}]}\n```\n\nNext').map((b) => b.t)).toEqual(['p', 'p']);
  });
  it('a progress with one value beside its type draws', () => {
    const s = readVisual('{"type":"progress","title":"Progress bar: this demo","value":0.9}')!;
    expect(problem(s)).toBeNull();
    expect(s.points[0].value).toBe(0.9);
  });
});
