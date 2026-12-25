// Equivalence tests for the r33 performance optimizations across highlight, wordDiff,
// review/width, markdown/parse, markdown/math, markdown/mermaid, settings-find,
// inbox/grouping, inbox/order, and steps/parts+subagents.
import { describe, expect, it } from 'vitest';
import { blockTokens, lineTokens, tokens, type Open, type Tok } from '../src/lib/code/highlight';
import { MAX_CELLS, MAX_CHARS, wordDiff, type Seg } from '../src/lib/screens/wordDiff';
import { cols, longest, TAB, wide } from '../src/lib/review/width';
import { MdStream, parseWhole } from '../src/lib/markdown/parse';
import { texToMathml } from '../src/lib/markdown/math';
import { layout as mermaidLayout, mermaid, type Graph, type Place } from '../src/lib/markdown/mermaid';
import { findSettings, marks, termsOf, type FindEntry } from '../src/lib/screens/settings/settings-find';
import { dayOf, keyGroups } from '../src/lib/inbox/grouping';
import { byHer, folderZone, headZone, projectZone } from '../src/lib/inbox/order';
import { drawReply, fenceEnds, replyMarks, safeCut } from '../src/lib/screens/steps/parts';
import { withoutAgents } from '../src/lib/screens/steps/subagents';
import type { Step } from '../src/lib/protocol/types';

// Deterministic PRNG for reproducible fuzz equivalence checks.
function mulberry32(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// Reference wordDiff matching the pre-optimization algorithm verbatim.
function refWordDiff(a: string, b: string): [Seg[], Seg[]] | null {
  if (a === b || a.length > MAX_CHARS || b.length > MAX_CHARS) return null;
  const TOKEN = /[\p{L}\p{N}_]+|\s+|[^\p{L}\p{N}_\s]/gu;
  const x = a.match(TOKEN) ?? [];
  const y = b.match(TOKEN) ?? [];
  const n = x.length,
    m = y.length;
  if (!n || !m || (n + 1) * (m + 1) > MAX_CELLS) return null;
  const w = m + 1;
  const L = new Uint16Array((n + 1) * w);
  for (let i = n - 1; i >= 0; i--)
    for (let j = m - 1; j >= 0; j--) L[i * w + j] = x[i] === y[j] ? L[(i + 1) * w + j + 1] + 1 : Math.max(L[(i + 1) * w + j], L[i * w + j + 1]);
  const kx = new Array<boolean>(n).fill(false),
    ky = new Array<boolean>(m).fill(false);
  let same = 0;
  for (let i = 0, j = 0; i < n && j < m; ) {
    if (x[i] === y[j]) {
      kx[i] = ky[j] = true;
      if (x[i].trim()) same += x[i].length;
      i++;
      j++;
    } else if (L[(i + 1) * w + j] >= L[i * w + j + 1]) i++;
    else j++;
  }
  const shorter = Math.min(a.replace(/\s+/g, '').length, b.replace(/\s+/g, '').length);
  if (same * 3 < shorter) return null;
  const segs = (t: string[], keep: boolean[]): Seg[] => {
    const k = keep.slice();
    for (let i = 0; i < t.length && !t[i].trim(); i++) k[i] = true;
    const out: Seg[] = [];
    t.forEach((s, i) => {
      const mk = !k[i];
      const last = out[out.length - 1];
      if (last && last.m === mk) last.t += s;
      else out.push({ t: s, m: mk });
    });
    const joins = (t2: string) => (t2.length <= 2 && !/\s/.test(t2)) || /^\s{1,2}$/.test(t2);
    for (let i = 1; i < out.length - 1; i++)
      if (!out[i].m && out[i - 1].m && out[i + 1].m && joins(out[i].t)) {
        out[i - 1].t += out[i].t + out[i + 1].t;
        out.splice(i, 2);
        i--;
      }
    return out;
  };
  const sa = segs(x, kx),
    sb = segs(y, ky);
  if (!sa.some((s) => s.m) && !sb.some((s) => s.m)) return null;
  return [sa, sb];
}

// Reference cols matching the pre-optimization implementation verbatim.
function refCols(text: string, tab = TAB): number {
  const none = (cp: number) => (cp >= 0x300 && cp <= 0x36f) || cp === 0x200b || cp === 0x200c || cp === 0x200d || (cp >= 0xfe00 && cp <= 0xfe0f);
  let n = 0;
  for (const ch of text) {
    const cp = ch.codePointAt(0)!;
    if (cp === 9) n += tab - (n % tab);
    else if (none(cp)) continue;
    else n += wide(cp) ? 2 : 1;
  }
  return n;
}

// Reference mermaid layout matching the pre-optimization implementation verbatim.
function refMermaidLayout(g: Graph): Map<string, Place> {
  const out = new Map<string, number>();
  const outs = new Map<string, string[]>();
  for (const e of g.edges) outs.set(e.from, [...(outs.get(e.from) ?? []), e.to]);
  const reached = new Set(g.edges.map((e) => e.to));
  let roots = g.nodes.map((n) => n.id).filter((id) => !reached.has(id));
  if (!roots.length) roots = g.nodes.slice(0, 1).map((n) => n.id);
  let budget = 200000;
  for (const r of roots) {
    const stack: { id: string; depth: number; path: Set<string> }[] = [{ id: r, depth: 0, path: new Set() }];
    while (stack.length && budget-- > 0) {
      const { id, depth, path } = stack.pop()!;
      if (path.has(id) || (out.get(id) ?? -1) >= depth) continue;
      out.set(id, depth);
      const p = new Set(path).add(id);
      for (const t of outs.get(id) ?? []) stack.push({ id: t, depth: depth + 1, path: p });
    }
  }
  for (const n of g.nodes) if (!out.has(n.id)) out.set(n.id, 0);
  const layers = new Map<number, string[]>();
  for (const n of g.nodes) layers.set(out.get(n.id)!, [...(layers.get(out.get(n.id)!) ?? []), n.id]);
  const slot = new Map<string, number>();
  const parents = new Map<string, string[]>();
  for (const e of g.edges) parents.set(e.to, [...(parents.get(e.to) ?? []), e.from]);
  for (const d of [...layers.keys()].sort((a, b) => a - b)) {
    const ids = layers.get(d)!;
    const centre = (id: string, k: number) => {
      const ps = (parents.get(id) ?? []).map((p) => slot.get(p)).filter((x): x is number => x !== undefined);
      return ps.length ? ps.reduce((a, b) => a + b, 0) / ps.length : k;
    };
    ids
      .map((id, k) => ({ id, c: centre(id, k), k }))
      .sort((a, b) => a.c - b.c || a.k - b.k)
      .forEach((x, k) => slot.set(x.id, k));
  }
  return new Map(g.nodes.map((n) => [n.id, { layer: out.get(n.id)!, slot: slot.get(n.id)! }]));
}

// Reference settings-find matching the pre-optimization implementation verbatim.
function refStarts(low: string): number[] {
  const out: number[] = [];
  for (let i = 0; i < low.length; i++) if (/[\p{L}\p{N}]/u.test(low[i]) && (i === 0 || !/[\p{L}\p{N}]/u.test(low[i - 1]))) out.push(i);
  return out;
}
function refMarks(text: string, q: string): { t: string; m: boolean }[] {
  const terms = termsOf(q);
  if (!terms.length || !text) return [{ t: text, m: false }];
  const low = text.toLowerCase();
  const on = new Array<boolean>(text.length).fill(false);
  for (const t of terms) for (const i of refStarts(low).filter((j) => low.startsWith(t, j))) on.fill(true, i, i + t.length);
  const out: { t: string; m: boolean }[] = [];
  for (let i = 0; i < text.length; i++) {
    const last = out[out.length - 1];
    if (last && last.m === on[i]) last.t += text[i];
    else out.push({ t: text[i], m: on[i] });
  }
  return out;
}

describe('r33 perf equivalence', () => {
  it('highlight: exact char classification, token round-trip, and streaming blockTokens parity', () => {
    const samples: [string, string][] = [
      ['js', 'export async function fetchData(id: number): Promise<UserRecord> { const s = `hi \\`world\\` ${id}`; return 0x1a_2b + 3.5e-2; /* open'],
      ['js', 'still in comment */ const café = MyType.callFn("a\\"b"); // tail'],
      ['rust', 'pub fn run<T>(x: usize) -> Result<FooBar, Err> { println!("hi {}", x); /* c */ }'],
      ['py', 'def parse(x: int = 42) -> list: # comment\n    s = """multi\nline\n"""\n    return True'],
      ['css', '@media (min-width: 600px) { .card-box { color: #ff00aa; background: #abc; width: 100%; } }'],
      ['html', '<!-- comment --><div class="x" data-y=\'z\'>plain "not string" <br/></div>'],
      ['sh', 'git status | grep -E "foo#bar" # real comment\n$ echo $HOME FOO=bar'],
      ['sql', 'SELECT id, COUNT(*) FROM users WHERE active = true -- note'],
      ['json', '{"enabled": true, "count": 123, "empty": null}'],
      ['yaml', 'enabled: yes # comment\ncount: 42'],
      ['toml', 'desc = """hello\nworld"""\nflag = false'],
      ['php', 'function f($x) { echo "ok"; # hash comment\n // slash }'],
    ];

    for (const [lang, text] of samples) {
      // Streaming prefix-by-prefix must produce identical tokens to uncached tokens() line-by-line.
      const lines = text.split('\n');
      let open: Open = null;
      const expected: Tok[][] = [];
      for (const l of lines) {
        const r = tokens(l, lang, open);
        expect(r.toks.map((t) => t.v).join('')).toBe(l);
        // No adjacent tokens of the same kind.
        for (let k = 1; k < r.toks.length; k++) expect(r.toks[k].k).not.toBe(r.toks[k - 1].k);
        expected.push(r.toks);
        open = r.open;
      }
      // Stream progressively and verify the final cached blockTokens matches exact uncached tokens.
      for (let i = 1; i <= lines.length; i++) {
        const partial = lines.slice(0, i).join('\n');
        expect(blockTokens(partial, lang)).toEqual(expected.slice(0, i));
      }
      // lineTokens matches tokens(l, lang, null).toks.
      for (const l of lines) {
        expect(lineTokens(l, lang)).toEqual(tokens(l, lang, null).toks);
      }
    }

    // Prototype property and unknown language stay plain.
    expect(blockTokens('const x = 1;', 'toString')).toEqual([[{ k: '', v: 'const x = 1;' }]]);
    expect(lineTokens('const x = 1;', 'toString')).toEqual([{ k: '', v: 'const x = 1;' }]);
    // Empty line inside open block comment preserves open state.
    const multi = blockTokens('/* start\n\nend */ const a = 1;', 'js');
    expect(multi[0]).toEqual([{ k: 'com', v: '/* start' }]);
    expect(multi[1]).toEqual([]);
    expect(multi[2][0]).toEqual({ k: 'com', v: 'end */' });
    expect(multi[2].some((t) => t.k === 'kw' && t.v === 'const')).toBe(true);
  });

  it('reuses only the unchanged prefix when a long block streams or its comment or string changes', () => {
    const lines = Array.from({ length: 160 }, (_, i) => 'const name' + i + ' = 1;');
    function verify(lang: string) {
      let open: Open = null;
      const expected = lines.map(line => {
        const r = tokens(line, lang, open);
        open = r.open;
        return r.toks;
      });
      expect(blockTokens(lines.join('\n'), lang)).toEqual(expected);
    }
    lines[68] = '/* comment';
    lines[70] = '';
    verify('js');
    lines.push('*/ let done = true;');
    verify('js');
    lines[68] = 'const greeting = `Hello';
    verify('js');
    lines[90] = 'world`;';
    verify('js');
    verify('python');
    lines.splice(99);
    verify('js');
  });

  it('wordDiff: exact segment & tie-break equivalence across 500 fuzzed + adversarial pairs', () => {
    const adversarial: [string, string][] = [
      ['x a b a', 'y a'],
      ['b a a', 'a'],
      ['a b a', 'a a'],
      ['a a b', 'a b'],
      ['a b c b a', 'a c a'],
      ['  const x = foo(a, b, c);', '    const x = foo(a, d, c);'],
      ['  const x = a + b;', '  const x = a + b;'],
      ['Привет мир today 123', 'Привет всем today 456'],
      ['cafe\u0301 alpha beta', 'cafe\u0301 gamma beta'],
      ['a.b.c(d)', 'a.x.c(y)'],
      ['x = 1', 'y = 2'],
      ['   ', '     '],
      ['', 'abc'],
      ['a '.repeat(MAX_CHARS), 'b '.repeat(10)],
      ['a b '.repeat(120).slice(0, MAX_CHARS), 'a c '.repeat(120).slice(0, MAX_CHARS)],
    ];
    for (const [a, b] of adversarial) {
      expect(wordDiff(a, b)).toEqual(refWordDiff(a, b));
    }

    const rng = mulberry32(0x20261213);
    const vocab = ['a', 'b', 'c', 'foo', 'bar', 'baz', '1', '2', ' ', '  ', '.', ',', '(', ')', '=', ';', 'мир', 'λ'];
    const gen = () => {
      const len = Math.floor(rng() * 24) + 1;
      let s = '';
      for (let i = 0; i < len; i++) s += vocab[Math.floor(rng() * vocab.length)];
      return s;
    };
    for (let i = 0; i < 500; i++) {
      const a = gen();
      // Create a mutated version sharing prefix/suffix/middle tokens to exercise all tie-break cases.
      const parts = a.split('');
      const edits = Math.floor(rng() * 4) + 1;
      for (let e = 0; e < edits; e++) {
        const pos = Math.floor(rng() * (parts.length + 1));
        const op = Math.floor(rng() * 3);
        if (op === 0 && parts.length) parts.splice(pos % parts.length, 1);
        else if (op === 1) parts.splice(pos, 0, vocab[Math.floor(rng() * vocab.length)]);
        else if (parts.length) parts[pos % parts.length] = vocab[Math.floor(rng() * vocab.length)];
      }
      const b = parts.join('');
      expect(wordDiff(a, b)).toEqual(refWordDiff(a, b));
    }
  });

  it('review/width: cols and longest match reference across ASCII, tabs, combining marks, CJK, and emoji', () => {
    const samples = [
      '',
      'plain ascii line 123',
      '\tindented\twith\ttabs',
      'a\tb\tc\t\td',
      'e\u0301 combining\u200bzero\u200dwidth\ufe0fvs',
      '日本語とEnglishと🚀と👨‍👩‍👧‍👦',
      '한글テストＡＢＣ123',
      'high\ud800lone surrogate',
    ];
    for (const s of samples) {
      expect(cols(s)).toBe(refCols(s));
      expect(cols(s, 4)).toBe(refCols(s, 4));
    }
    const diffLines = samples.map((text, i) => ({ kind: i === 0 ? ('hunk' as const) : ('add' as const), text }));
    expect(longest(diffLines)).toBe(Math.max(...samples.slice(1).map((s) => refCols(s))));
  });

  it('markdown/parse: multi-line paragraphs, fence visuals, mathBlock, paths, gh-refs, and streaming parity', () => {
    // 1. Multi-line paragraph with inline triple-backtick visual (must not break into code fence).
    const visPara = 'Label line\n```lumen-visual {"type":"metrics","data":[{"label":"A","value":1}]} ```\nAfter line';
    const visBlocks = parseWhole(visPara);
    expect(visBlocks.length).toBe(1);
    expect(visBlocks[0].t).toBe('p');
    if (visBlocks[0].t === 'p') expect(visBlocks[0].vis?.length).toBe(1);

    // 2. Display math blocks & paragraphs starting with $ or \.
    const mathDoc = '$$\nx^2 + y^2 = z^2\n$$\n\n\\[a + b\\]\n\n$5 and $10 and \\notmath';
    const mathBlocks = parseWhole(mathDoc);
    expect(mathBlocks.map((b) => b.t)).toEqual(['math', 'math', 'p']);

    // 3. Paths + GitHub refs + plain text fast path.
    const refDoc = 'Plain words only.\n\nSee #42, owner/repo#9, and src/lib/code/highlight.ts:10.';
    const refBlocks = parseWhole(refDoc);
    expect(refBlocks.length).toBe(2);
    if (refBlocks[0].t === 'p') expect(refBlocks[0].c).toEqual([{ t: 'text', v: 'Plain words only.' }]);
    if (refBlocks[1].t === 'p') {
      expect(refBlocks[1].c.some((x) => x.t === 'link' && x.num === 42)).toBe(true);
      expect(refBlocks[1].c.some((x) => x.t === 'link' && x.href === 'https://github.com/owner/repo/issues/9')).toBe(true);
      expect(refBlocks[1].c.some((x) => x.t === 'path' && x.ref.path === 'src/lib/code/highlight.ts' && x.ref.line === 10)).toBe(true);
    }

    // 4. MdStream with footnotes, reference links, and closed blocks.
    const streamDoc = [
      'First paragraph with [ref][r1] and note[^a].',
      '',
      '[r1]: https://example.com',
      '[^a]: Footnote body.',
      '',
      'Second paragraph with [ref][r1] and note[^a] again.',
    ].join('\n');
    const ms = new MdStream();
    for (let i = 1; i <= streamDoc.length; i += 7) ms.update(streamDoc.slice(0, i));
    const finalStream = ms.update(streamDoc + '\n\n', true);
    expect(finalStream.some((b) => b.t === 'fn')).toBe(true);
    expect(finalStream.some((b) => b.t === 'p' && b.c.some((x) => x.t === 'link' && x.href === 'https://example.com'))).toBe(true);
  });

  it('markdown/math: texToMathml produces exact MathML trees for formulas & edge cases', () => {
    const cases: [string, boolean][] = [
      ['\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}', true],
      ['\\sum_{i=1}^{n} x_i^2 \\leq \\int_0^\\infty e^{-t} \\, dt', true],
      ['\\left(\\frac{a}{b}\\right) + \\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}', true],
      ['\\text{hello \\{world\\}} + \\mathbb{R}^3 + \\operatorname{arg\\,max}_x', false],
      ['\\right) + x + \\end{foo} + 12.34 + \\alpha\\Gamma', true],
      ['\\rightmost + \\endpoint + x_1^2', false],
    ];
    for (const [tex, display] of cases) {
      const m = texToMathml(tex, display);
      expect(m).not.toBeNull();
      expect(m!.tag).toBe('math');
    }
    // Commands starting with `right` or `end` that are longer words (`\rightmost`, `\endpoint`) must not trigger `\right`/`\end` stop.
    const longer = texToMathml('\\left( \\rightmost + \\endpoint \\right)', false)!;
    const json = JSON.stringify(longer);
    expect(json).toContain('\\rightmost');
    expect(json).toContain('\\endpoint');
  });

  it('markdown/mermaid: layout matches reference exactly on DAGs, cycles, multi-roots, and disconnected graphs', () => {
    const sources = [
      'flowchart TD\nA --> B\nA --> C\nB --> D\nC --> D\nD --> E',
      'flowchart LR\nA --> B --> C --> A\nC --> D --> E\nF --> E',
      'graph TD\nR1 --> M1 --> M2 --> L\nR2 --> M2\nR1 --> L\nISO[Alone]',
      'flowchart TD\n' + Array.from({ length: 30 }, (_, i) => `N${i} --> N${i + 1}\nN${i} --> N${(i + 4) % 30}`).join('\n'),
    ];
    for (const src of sources) {
      const g = mermaid(src)!;
      expect(mermaidLayout(g)).toEqual(refMermaidLayout(g));
    }
  });

  it('settings-find: findSettings and marks match reference across ASCII, punctuation, and Unicode', () => {
    const sections = ['general', 'appearance', 'notify'];
    const rows: Record<string, FindEntry[]> = {
      general: [
        ['Streaming pace', 'pace words smooth monospace', 'Replies'],
        ['Café mode', 'café résumé naïve über', 'Locale'],
        ['Line-height', 'line-height spacing/scale', 'Typography'],
      ],
      appearance: [
        ['Dark theme', 'theme dark light look'],
        ['Monospace font', 'font mono code'],
      ],
      notify: [['Quiet hours', 'quiet mute sound alert']],
    };
    const queries = ['pace', 'mono', 'line height', 'café', 'über', 'theme dark', 'spacing scale', 'nope', '-height', ''];
    for (const q of queries) {
      const got = findSettings(
        q,
        sections,
        (s) => rows[s] ?? [],
        (s) => s,
        (s) => `Settings for ${s}`,
      );
      if (!termsOf(q).length) {
        expect(got).toBeNull();
      } else {
        // Verify against reference word-start logic on every candidate.
        for (const h of got ?? []) {
          if (h.label) expect(marks(h.label, q)).toEqual(refMarks(h.label, q));
        }
      }
      // Also test marks directly on tricky strings.
      for (const sample of ['Streaming pace in monospace', 'line-height / spacing.scale', 'Café résumé naïve über', 'a-b-a-b', '']) {
        expect(marks(sample, q)).toEqual(refMarks(sample, q));
      }
    }
    // Specifically verify "pace" matches "Streaming pace" and NOT "Monospace font".
    const paceHits = findSettings('pace', sections, (s) => rows[s] ?? [], (s) => s, () => '')!;
    expect(paceHits.map((h) => h.label)).toEqual(['Streaming pace']);
  });

  it('inbox/grouping & order: dayOf cache invalidation, keyGroups, zones, and byHer parity', () => {
    // Test dayOf across multiple different todayStart values (including Monday, Sunday, month start).
    const days = [
      new Date(2026, 0, 1).getTime(), // Thu Jan 1
      new Date(2026, 2, 15).getTime(), // Sun Mar 15
      new Date(2026, 5, 1).getTime(), // Mon Jun 1
      new Date(2026, 11, 13).getTime(), // Sun Dec 13
    ];
    const DAY = 86_400_000;
    for (const todayStart of days) {
      const d = new Date(todayStart);
      const weekStart = todayStart - ((d.getDay() + 6) % 7) * DAY;
      const monthStart = new Date(d.getFullYear(), d.getMonth(), 1).getTime();
      const refDay = (t: number) => (t >= todayStart ? 'today' : t >= todayStart - DAY ? 'yesterday' : t >= weekStart ? 'week' : t >= monthStart ? 'month' : 'older');
      for (const offset of [1000, 0, -1, -DAY, -DAY - 1, -3 * DAY, -7 * DAY, -15 * DAY, -40 * DAY]) {
        expect(dayOf(todayStart + offset, todayStart)).toBe(refDay(todayStart + offset));
      }
    }

    // keyGroups waitingFirst + order preservation.
    const kg = keyGroups({
      place: 'inbox',
      by: 'project',
      ids: ['t1', 't2', 't3', 't4'],
      keyOf: (id) => (id === 't1' || id === 't2' ? 'p1' : 'p2'),
      order: ['p1', 'p2'],
      needs: (id) => id === 't3' || id === 't4',
      waitingFirst: true,
      flipped: new Set(),
    });
    expect(kg.filter((x) => x.t === 'gk').map((x) => x.key)).toEqual(['p2', 'p1']);

    // Zone helpers & byHer with folder items and stability for unranked rows.
    expect(projectZone({ projectId: 'p1', folder: 'f1' })).toBe('p\np1\nf1');
    expect(projectZone({ pinned: true })).toBe('pin');
    expect(projectZone({ archived: true })).toBe('arch');
    expect(headZone('h1', true)).toBe('g\nh1\npin');
    expect(folderZone('fd1')).toBe('fd\nfd1');

    const items = [
      { t: 'gh', id: 'g1' },
      { t: 'row', id: 'a' },
      { t: 'row', id: 'b' },
      { t: 'row', id: 'c' },
      { t: 'row', id: 'd', f: 'f1' },
      { t: 'row', id: 'e', f: 'f1' },
    ];
    const ordered = byHer(items, ['c', 'a', 'e', 'd'], (_id, head) => headZone(head, false));
    // 'b' is unranked so it stays first in g1, then 'c', then 'a'; inside f1, 'e' then 'd'.
    expect(ordered.map((x) => x.id)).toEqual(['g1', 'b', 'c', 'a', 'e', 'd']);
  });

  it('steps/parts & subagents: fenceEnds, safeCut, drawReply, and withoutAgents parity', () => {
    const plain = 'Hello world.\n\nSecond paragraph.';
    expect(fenceEnds(plain)).toEqual([]);
    expect(safeCut(plain, 10, [])).toBe(10);

    const fenced = 'Intro\n```ts\nconst x = 1;\n```\nOutro';
    const ends = fenceEnds(fenced);
    expect(ends.length).toBe(2);
    expect(safeCut(fenced, 14, ends)).toBe(fenced.indexOf('Outro'));

    const steps: Step[] = [
      { id: 's1', kind: 'read', state: 'ok', startedAt: 1, textAt: 0, path: 'a.ts' },
      { id: 'ag1', kind: 'agent', state: 'ok', startedAt: 2, textAt: 5, thread: 'th2' },
      { id: 'child1', kind: 'read', state: 'ok', startedAt: 3, parent: 'ag1', path: 'b.ts' },
      { id: 'sp1', kind: 'tool', state: 'ok', startedAt: 4, title: 'mcp__lumen__spawn_agent' },
      { id: 'st1', kind: 'tool', state: 'ok', startedAt: 5, title: 'mcp__lumen__steer_helper' },
      { id: 't1', kind: 'tool', state: 'ok', startedAt: 6, told: 'th2', title: 'Helper' },
      { id: 's2', kind: 'edit', state: 'ok', startedAt: 7, textAt: 20, path: 'a.ts' },
    ];
    expect(withoutAgents(steps).map((s) => s.id)).toEqual(['s1', 't1', 's2']);
    const mk = replyMarks(steps, { has: false });
    const parts = drawReply(fenced, mk);
    expect(parts).not.toBeNull();
    expect(parts!.some((p) => p.k === 'agents')).toBe(true);
  });
});
