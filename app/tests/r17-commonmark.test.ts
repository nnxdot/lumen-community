// Round 17: the CommonMark spec's own examples (0.31.2, 652 of them) read by Lumen's reply reader and written back as
// the spec's HTML (tests/md-html.ts), section by section. The spec is the `commonmark-spec` package (a dev dependency;
// LUMEN_CM_SPEC may point at another copy). An example whose HTML needs raw HTML drawn as HTML (markdown-it gives a
// different page with HTML on and off) is counted apart: Lumen shows that HTML as its text, on purpose.
// Round 17, lane visuals had 272 of 652 with Lumen's own reader; lane markdown reads with markdown-it.
import { describe, expect, it } from 'vitest';
import { createRequire } from 'node:module';
import MarkdownIt from 'markdown-it';
import { parseWhole } from '../src/lib/markdown/parse';
import { html, norm } from './md-html';

const req = createRequire(import.meta.url);
let SPEC = process.env.LUMEN_CM_SPEC;
try {
  SPEC ??= req.resolve('commonmark-spec');
} catch {
  /* not installed: skipped */
}
const on = new MarkdownIt('commonmark', { html: true });
const off = new MarkdownIt('commonmark', { html: false });

describe.skipIf(!SPEC)('the CommonMark spec, example by example', () => {
  it('reads each example as the spec writes it; the counts per section', () => {
    const tests: { markdown: string; html: string; section: string; example: number }[] = req(SPEC!).tests;
    const by = new Map<string, [number, number]>();
    let pass = 0;
    let rawPass = 0;
    let raw = 0;
    const failed: number[] = [];
    for (const t of tests) {
      const md = t.markdown.replace(/→/g, '\t');
      const isHtml = on.render(md) !== off.render(md);
      let got = '';
      try {
        got = html(parseWhole(md));
      } catch (e) {
        got = '(threw) ' + String(e);
      }
      const ok = norm(got) === norm(t.html.replace(/→/g, '\t'));
      if (isHtml) {
        raw++;
        if (ok) rawPass++;
        continue;
      }
      const s = by.get(t.section) ?? [0, 0];
      by.set(t.section, [s[0] + (ok ? 1 : 0), s[1] + 1]);
      if (ok) pass++;
      else failed.push(t.example);
    }
    const n = tests.length - raw;
    console.log(
      `CommonMark ${pass} of ${n} without raw HTML; ${rawPass} of ${raw} that need raw HTML drawn as HTML (shown as text on purpose)\n` +
        [...by].filter(([, [a, m]]) => a < m).map(([k, [a, m]]) => `  ${k}: ${a} of ${m}`).join('\n') +
        `\n  not passing: ${failed.join(', ')}`,
    );
    // The floor is what this tree reaches; a change that reads fewer of them fails.
    expect(pass).toBeGreaterThanOrEqual(Number(process.env.LUMEN_CM_FLOOR ?? 575));
  });
});
