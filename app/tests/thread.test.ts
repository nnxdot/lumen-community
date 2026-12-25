// Lane C, a thread (Next/docs/reports/R4-THREAD.md): the highlighter's pieces (POLISH.md 3) and their colours'
// contrast on every ground code sits on, in every accent's greys.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import { ACCENT_SETS, cr } from '../tools/accents.mjs';
import { blockTokens, langOf, lineTokens, tokens, type Tok } from '../src/lib/code/highlight';
import { splitTokens } from '../src/lib/code/split';

const css = fs.readFileSync(new URL('../src/app.css', import.meta.url), 'utf8');
const theme = (name: string) => css.match(new RegExp(`--color-${name}: (#[0-9a-f]{6})`))?.[1] as string;
const kinds = (t: Tok[]) => t.filter((x) => x.k).map((x) => `${x.k}:${x.v.trim()}`);
const joined = (t: Tok[]) => t.map((x) => x.v).join('');

describe('the highlighter', () => {
  it('knows a language by a fence word or a path, and none it does not', () => {
    expect(langOf('ts')).toBe('js');
    expect(langOf('src/lib/a.svelte')).toBe('js');
    expect(langOf('Server/lumen-server.py')).toBe('py');
    expect(langOf('crates/x/src/lib.rs')).toBe('rust');
    expect(langOf('Compose/shared/UsageMeter.kt')).toBe('kotlin');
    expect(langOf('bash')).toBe('sh');
    expect(langOf('Dockerfile')).toBe('sh');
    expect(langOf('C:\\work\\a.json')).toBe('json');
    expect(langOf('README.md')).toBeNull();
    expect(langOf('')).toBeNull();
    expect(langOf(undefined)).toBeNull();
  });
  it('gives back the line exactly, in pieces', () => {
    const lines = ['    Bar(fraction = left, label = "${window.name} left")', 'fn main() { let x: u32 = 0x1f; // note', "const s = 'it\\'s' + `a ${b}`;", '  ', 'SELECT id FROM t WHERE n > 3 -- why', '<a href="x">Text "not a string"</a>', ''];
    for (const l of lines) for (const lang of ['kotlin', 'rust', 'js', 'sql', 'html', 'sh', null]) expect(joined(tokens(l, lang).toks)).toBe(l);
  });
  it('tells keywords, strings, numbers, calls, types and comments apart', () => {
    expect(kinds(lineTokens('    val left = window.left(now)', 'kotlin'))).toEqual(['kw:val', 'call:left']);
    expect(kinds(lineTokens('Spacer(Modifier.height(4.dp))', 'kotlin'))).toEqual(['call:Spacer', 'type:Modifier', 'call:height', 'num:4']);
    expect(kinds(lineTokens('if (window.kind == LimitKind.Monthly) {', 'kotlin'))).toEqual(['kw:if', 'type:LimitKind', 'type:Monthly']);
    expect(kinds(lineTokens('let n: u32 = 42; // the answer', 'rust'))).toEqual(['kw:let', 'type:u32', 'num:42', 'com:// the answer']);
    expect(kinds(lineTokens('println!("{}", n);', 'rust'))).toEqual(['call:println!', 'str:"{}"']);
    expect(kinds(lineTokens('def run(self, n=3):  # go', 'py'))).toEqual(['kw:def', 'call:run', 'kw:self', 'num:3', 'com:# go']);
    expect(kinds(lineTokens('npm test -- --tests PagedListTest # all', 'sh'))).toEqual(['call:npm', 'com:# all']);
    expect(kinds(lineTokens('cd app && git log $REF', 'sh'))).toEqual(['call:cd', 'call:git', 'type:$REF']);
    expect(kinds(lineTokens('{"a": 1, "b": true}', 'json'))).toEqual(['str:"a"', 'num:1', 'str:"b"', 'kw:true']);
    expect(kinds(lineTokens('select * from t where id = 3', 'sql'))).toEqual(['kw:select', 'kw:from', 'kw:where', 'num:3']);
    expect(kinds(lineTokens('.a { color: #fff; margin: 4px } /* x */', 'css'))).toEqual(['num:#fff', 'num:4px', 'com:/* x */']);
    expect(kinds(lineTokens('<div class="x">hi "there"</div>', 'html'))).toEqual(['kw:<div', 'str:"x"', 'kw:>', 'kw:</div>']);
    // A word with a number in it is not a number; a string's escaped quote does not end it.
    expect(kinds(lineTokens('const v2 = "a\\"b";', 'js'))).toEqual(['kw:const', 'str:"a\\"b"']);
  });
  it('carries a block comment and a long string to the next line of a block', () => {
    const b = blockTokens('/* one\n two */ let a = 1;\nconst s = `x\ny` + f();', 'js');
    expect(kinds(b[0])).toEqual(['com:/* one']);
    expect(kinds(b[1])).toEqual(['com:two */', 'kw:let', 'num:1']);
    expect(kinds(b[2])).toEqual(['kw:const', 'str:`x']);
    expect(kinds(b[3])).toEqual(['str:y`', 'call:f']);
    const p = blockTokens('"""doc\nstill doc"""\nx = 1', 'py');
    expect(kinds(p[1])).toEqual(['str:still doc"""']);
    expect(kinds(p[2])).toEqual(['num:1']);
  });
  it("cuts a line's pieces where a word diff's parts begin and end, keeping their colours", () => {
    const line = 'val label = window.label(LeftOrUsed.current)';
    const parts = [{ t: 'val label = window.' }, { t: 'label(LeftOrUsed', m: true }, { t: '.current)' }];
    const c = splitTokens(lineTokens(line, 'kotlin'), parts);
    expect(c.map((x) => x.toks.map((t) => t.v).join(''))).toEqual(parts.map((x) => x.t));
    expect(c[1].m).toBe(true);
    expect(c[1].toks.filter((t) => t.k).map((t) => `${t.k}:${t.v}`)).toEqual(['call:label', 'type:LeftOrUsed']);
    expect(splitTokens([{ k: '', v: 'ab' }], [{ t: 'a', m: true }, { t: 'b' }]).map((x) => x.toks[0].v)).toEqual(['a', 'b']);
  });
  it('draws a language it does not know plain', () => {
    expect(lineTokens('anything (at) all 3', null)).toEqual([{ k: '', v: 'anything (at) all 3' }]);
    expect(blockTokens('a\nb', null).map(joined)).toEqual(['a', 'b']);
  });
  it('reads a long line once and a big block quickly', () => {
    const big = Array.from({ length: 5000 }, (_, i) => `  const x${i} = call(${i}, "s", other.thing) // n`).join('\n');
    const t0 = performance.now();
    const b = blockTokens(big, 'js');
    expect(b.length).toBe(5000);
    expect(performance.now() - t0).toBeLessThan(400);
    // Past 2,000 lines a block is plain.
    expect(b[4999]).toEqual([{ k: '', v: '  const x4999 = call(4999, "s", other.thing) // n' }]);
  });
});

describe('the code colours hold 4.5:1', () => {
  it('on white, a code block, the added and removed lines, a chip, in every accent', () => {
    const syn = ['syn-kw', 'syn-str', 'syn-num', 'syn-call', 'syn-type'].map(theme);
    const grounds = ['#ffffff', theme('head'), theme('dadd'), theme('ddel')];
    for (const c of syn) for (const g of grounds) expect(cr(c, g), `${c} on ${g}`).toBeGreaterThanOrEqual(4.5);
    // A comment is the third grey; inline code (25) is syn-kw on --s1; each accent has its own greys.
    for (const [a, s] of Object.entries(ACCENT_SETS as Record<string, Record<string, string>>)) {
      for (const g of [...grounds, s.s1]) expect(cr(s.m2, g), `${a} m2 on ${g}`).toBeGreaterThanOrEqual(4.5);
      expect(cr(theme('syn-kw'), s.s1), `${a} inline code`).toBeGreaterThanOrEqual(4.5);
    }
  });
});
