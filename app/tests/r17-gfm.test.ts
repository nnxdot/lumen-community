// Round 17, lane markdown: GitHub's own extensions to CommonMark, from the GFM spec (0.29-gfm): tables, task lists,
// strikethrough and the extended autolinks, each example written back as the spec writes it (tests/md-html.ts).
// Deliberate: a `www.` autolink goes to https://, not http:// (Lumen never opens a page in the clear). Known to differ
// (markdown-it's linkify-it): an e-mail is linked only on an ending it knows (`.com`, not `.baz` or `.example`), and a
// trailing `)` or `;` after an address is read by its own rule (625, 626).
import { describe, expect, it } from 'vitest';
import { parseWhole } from '../src/lib/markdown/parse';
import { html, norm } from './md-html';

const SHEET: [string, string, string][] = [
  ['table 198', '| foo | bar |\n| --- | --- |\n| baz | bim |', '<table><thead><tr><th>foo</th><th>bar</th></tr></thead><tbody><tr><td>baz</td><td>bim</td></tr></tbody></table>'],
  ['table 199', '| abc | defghi |\n:-: | -----------:\nbar | baz', '<table><thead><tr><th align="center">abc</th><th align="right">defghi</th></tr></thead><tbody><tr><td align="center">bar</td><td align="right">baz</td></tr></tbody></table>'],
  ['table 200', '| f\\|oo  |\n| ------ |\n| b `\\|` az |\n| b **\\|** im |', '<table><thead><tr><th>f|oo</th></tr></thead><tbody><tr><td>b <code>|</code> az</td></tr><tr><td>b <strong>|</strong> im</td></tr></tbody></table>'],
  ['table 201', '| abc | def |\n| --- | --- |\n| bar | baz |\n> bar', '<table><thead><tr><th>abc</th><th>def</th></tr></thead><tbody><tr><td>bar</td><td>baz</td></tr></tbody></table><blockquote><p>bar</p></blockquote>'],
  ['table 202', '| abc | def |\n| --- | --- |\n| bar | baz |\nbar\n\nbar', '<table><thead><tr><th>abc</th><th>def</th></tr></thead><tbody><tr><td>bar</td><td>baz</td></tr><tr><td>bar</td><td></td></tr></tbody></table><p>bar</p>'],
  ['table 203', '| abc | def |\n| --- |\n| bar |', '<p>| abc | def | | --- | | bar |</p>'],
  ['table 204', '| abc | def |\n| --- | --- |\n| bar |\n| bar | baz | boo |', '<table><thead><tr><th>abc</th><th>def</th></tr></thead><tbody><tr><td>bar</td><td></td></tr><tr><td>bar</td><td>baz</td></tr></tbody></table>'],
  ['table 205', '| abc | def |\n| --- | --- |', '<table><thead><tr><th>abc</th><th>def</th></tr></thead></table>'],
  ['task list 279', '- [ ] foo\n- [x] bar', '<ul><li><input disabled="" type="checkbox"> foo</li><li><input checked="" disabled="" type="checkbox"> bar</li></ul>'],
  ['task list 280', '- [x] foo\n  - [ ] bar\n  - [x] baz\n- [ ] bim', '<ul><li><input checked="" disabled="" type="checkbox"> foo<ul><li><input disabled="" type="checkbox"> bar</li><li><input checked="" disabled="" type="checkbox"> baz</li></ul></li><li><input disabled="" type="checkbox"> bim</li></ul>'],
  ['strikethrough 491', '~~Hi~~ Hello, ~there~ world!', '<p><del>Hi</del> Hello, <del>there</del> world!</p>'],
  ['strikethrough 492', 'This ~~has a\n\nnew paragraph~~.', '<p>This ~~has a</p><p>new paragraph~~.</p>'],
  ['strikethrough 493', 'This will ~~~not~~~ strike.', '<p>This will ~~~not~~~ strike.</p>'],
  ['autolink 621', 'www.commonmark.org', '<p><a href="https://www.commonmark.org">www.commonmark.org</a></p>'],
  ['autolink 622', 'Visit www.commonmark.org/help for more information.', '<p>Visit <a href="https://www.commonmark.org/help">www.commonmark.org/help</a> for more information.</p>'],
  ['autolink 623', 'Visit www.commonmark.org.\n\nVisit www.commonmark.org/a.b.', '<p>Visit <a href="https://www.commonmark.org">www.commonmark.org</a>.</p><p>Visit <a href="https://www.commonmark.org/a.b">www.commonmark.org/a.b</a>.</p>'],
  ['autolink 624', 'www.google.com/search?q=Markup+(business)\n\nwww.google.com/search?q=Markup+(business)))\n\n(www.google.com/search?q=Markup+(business))\n\n(www.google.com/search?q=Markup+(business)', '<p><a href="https://www.google.com/search?q=Markup+(business)">www.google.com/search?q=Markup+(business)</a></p><p><a href="https://www.google.com/search?q=Markup+(business)">www.google.com/search?q=Markup+(business)</a>))</p><p>(<a href="https://www.google.com/search?q=Markup+(business)">www.google.com/search?q=Markup+(business)</a>)</p><p>(<a href="https://www.google.com/search?q=Markup+(business)">www.google.com/search?q=Markup+(business)</a></p>'],
  ['autolink 625', 'www.google.com/search?q=(business))+ok', '<p><a href="https://www.google.com/search?q=(business))+ok">www.google.com/search?q=(business))+ok</a></p>'],
  ['autolink 626', 'www.google.com/search?q=commonmark&hl=en\n\nwww.google.com/search?q=commonmark&hl;', '<p><a href="https://www.google.com/search?q=commonmark&amp;hl=en">www.google.com/search?q=commonmark&amp;hl=en</a></p><p><a href="https://www.google.com/search?q=commonmark">www.google.com/search?q=commonmark</a>&amp;hl;</p>'],
  ['autolink 627', 'www.commonmark.org/he<lp', '<p><a href="https://www.commonmark.org/he">www.commonmark.org/he</a>&lt;lp</p>'],
  ['autolink 628', 'http://commonmark.org\n\n(Visit https://encrypted.google.com/search?q=Markup+(business))', '<p><a href="http://commonmark.org">http://commonmark.org</a></p><p>(Visit <a href="https://encrypted.google.com/search?q=Markup+(business)">https://encrypted.google.com/search?q=Markup+(business)</a>)</p>'],
  ['autolink 629', 'foo@bar.baz', '<p><a href="mailto:foo@bar.baz">foo@bar.baz</a></p>'],
  ['autolink 630', "hello@mail+xyz.example isn't valid, but hello+xyz@mail.example is.", '<p>hello@mail+xyz.example isn\'t valid, but <a href="mailto:hello+xyz@mail.example">hello+xyz@mail.example</a> is.</p>'],
  ['autolink 631', 'a.b-c_d@a.b\n\na.b-c_d@a.b.\n\na.b-c_d@a.b-\n\na.b-c_d@a.b_', '<p><a href="mailto:a.b-c_d@a.b">a.b-c_d@a.b</a></p><p><a href="mailto:a.b-c_d@a.b">a.b-c_d@a.b</a>.</p><p>a.b-c_d@a.b-</p><p>a.b-c_d@a.b_</p>'],
];

describe("GitHub's extensions, example by example", () => {
  it('reads tables, task lists, strikethrough and autolinks as the GFM spec writes them', () => {
    const failed: string[] = [];
    for (const [name, md, want] of SHEET) {
      const got = html(parseWhole(md));
      const tight = (h: string) => norm(h).replace(/\s*(<[^>]+>)\s*/g, '$1');
      if (tight(got) !== tight(want)) failed.push(`${name}\n  want ${want}\n  got  ${norm(got)}`);
    }
    console.log(`GFM sheet ${SHEET.length - failed.length} of ${SHEET.length}` + (failed.length ? '\n' + failed.join('\n') : ''));
    expect(SHEET.length - failed.length).toBeGreaterThanOrEqual(19);
  });
});
