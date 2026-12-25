// Round 17, lane markdown: how long the reply reader takes on a 50 KB reply while it streams (a few words an event,
// as an agent's text arrives) and read whole once. The times are printed; the bound is loose (a slow machine passes),
// so the number to compare is the printed one.
import { describe, expect, it } from 'vitest';
import { MdStream, parseWhole } from '../src/lib/markdown/parse';

/** A reply as agents write them: headings, paragraphs with code and links, lists, a table, fences, quotes. */
export function reply50k(): string {
  const parts: string[] = [];
  let n = 0;
  while (parts.join('\n\n').length < 50_000) {
    n++;
    parts.push(`## Step ${n}: the change in \`src/lib/part${n}.ts\``);
    parts.push(`I read **the reader** and *its tests* first. The cause is in [part${n}.ts](src/lib/part${n}.ts:${n * 3}), where a line ends early; see https://example.com/issue/${n} and #${n + 100}. It costs $x^2$ only when ~~never~~ needed.`);
    parts.push(`- one thing to check, with \`code\`\n- another, **bold** words\n  - nested under it\n- [x] a task done\n- [ ] one still open`);
    if (n % 3 === 0) parts.push(`| File | Lines | Note |\n|:--|--:|:-:|\n| a${n}.ts | ${n * 10} | kept |\n| b${n}.ts | ${n * 7} | \`moved\` |`);
    if (n % 2 === 0) parts.push('```ts\n' + Array.from({ length: 8 }, (_, k) => `const v${k} = read(${k}); // line ${k}`).join('\n') + '\n```');
    if (n % 4 === 0) parts.push(`> [!NOTE]\n> The note for step ${n}, with a [link](https://example.com/${n}).`);
  }
  return parts.join('\n\n');
}

describe('the reply reader on a 50 KB reply', () => {
  it('streams it a few words at a time, and reads it whole', () => {
    const text = reply50k();
    expect(text.length).toBeGreaterThan(50_000);
    // Warm the code paths once.
    parseWhole(text + ' ');
    const s0 = new MdStream();
    for (let at = 0; at < text.length; at += 400) s0.update(text.slice(0, at));
    const s = new MdStream();
    let events = 0;
    let worst = 0;
    const t0 = performance.now();
    for (let at = 24; at < text.length; at += 24) {
      const a = performance.now();
      s.update(text.slice(0, at));
      worst = Math.max(worst, performance.now() - a);
      events++;
    }
    s.update(text);
    const total = performance.now() - t0;
    const w0 = performance.now();
    parseWhole(text + '  ');
    const whole = performance.now() - w0;
    console.log(`50 KB reply (${text.length} chars): streamed in ${events} events, ${total.toFixed(1)} ms in all, ${((total / events) * 1000).toFixed(0)} µs an event, worst ${worst.toFixed(2)} ms; read whole ${whole.toFixed(1)} ms`);
    expect(total / events).toBeLessThan(5);
  });
});
