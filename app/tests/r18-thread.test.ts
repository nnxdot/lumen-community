// Round 18, lane thread: a reply's blocks keep their ids while it streams (parse.ts `carry`), so a visual that is
// drawn is never taken down and drawn again as the reply goes on.
import { expect, test } from 'vitest';
import { MdStream, type Block } from '../src/lib/markdown/parse';
// @ts-ignore a checker's module, plain JavaScript (typed on some trees, not others)
import { R17 } from '../checks/r17scenes.mjs';

function streamed(text: string, per = 3) {
  const s = new MdStream();
  const parts = text.match(/\S+\s*|\s+/g) ?? [];
  const seen: Block[][] = [];
  let acc = '';
  for (let i = 0; i < parts.length; i += per) {
    acc += parts.slice(i, i + per).join('');
    seen.push(s.update(acc));
  }
  seen.push(s.update(acc + '\n\n'));
  return seen;
}

test('every visual of her reply keeps one id from its first line to the reply end', () => {
  for (const form of ['fenced', 'ticks', 'inline']) {
    const runs = streamed(R17[form as keyof typeof R17]);
    const end = runs.at(-1)!;
    // Each block of the end, by place: once a block of that kind stood there, it had the id it ends with.
    end.forEach((b, i) => {
      for (const bs of runs) if (bs[i] && bs[i].t === b.t && (bs[i].t !== 'code' || i < bs.length - 1 || b.t === 'code')) {
        if (b.t === 'code') expect(bs[i].id, `${form}: block ${i}`).toBe(b.id);
      }
    });
    expect(new Set(end.map((b) => b.id)).size).toBe(end.length);
  }
});

test('a paragraph being written is the same block from its first word', () => {
  const runs = streamed('One two three four five six seven eight nine ten.\n\nAnd then another paragraph of words.', 2);
  const firstId = runs[0][0].id;
  for (const bs of runs) expect(bs[0].id).toBe(firstId);
});
