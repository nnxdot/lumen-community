// Round 18, lane steady (docs/reports/R18-STEADY.md): a reply read as ended and then read again a little shorter (the
// paced words, in the draw the reply ends in) keeps every block's id, so no drawn visual is taken down and made again.
import { describe, expect, it } from 'vitest';
import { MdStream, type Block } from '../src/lib/markdown/parse';

const card = (n: number) => `**Card ${n}**\n\`\`\`lumen-visual\n${JSON.stringify({ type: 'line', title: 'T' + n, data: [1, 2, n] })}\n\`\`\``;
const reply = [...Array.from({ length: 6 }, (_, i) => card(i)), 'Last words of the reply, about the models'].join('\n\n');
const ids = (bs: Block[]) => bs.map((b) => b.id);

describe('a reply that ends while its pace is behind', () => {
  it('keeps every block id through the ended read and the shorter paced read after it', () => {
    const s = new MdStream();
    let before: number[] = [];
    for (let i = 20; i < reply.length - 6; i += 37) before = ids(s.update(reply.slice(0, i)));
    const paced = reply.slice(0, reply.length - 4);
    const a = ids(s.update(paced));
    const ended = ids(s.update(reply + '\n\n', true));
    const again = ids(s.update(paced));
    const last = ids(s.update(reply + '\n\n', true));
    expect(a.slice(0, before.length - 1)).toEqual(before.slice(0, -1));
    expect(ended).toEqual(a);
    expect(again).toEqual(a);
    expect(last).toEqual(a);
  });
  it('still starts over when the closed text itself changes', () => {
    const s = new MdStream();
    const first = ids(s.update(reply));
    const changed = ids(s.update('A different start\n\n' + reply));
    expect(changed[0]).not.toBe(first[0]);
    expect(changed.some((x) => first.includes(x))).toBe(false);
  });
});
