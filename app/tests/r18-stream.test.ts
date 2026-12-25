// r18-stream: thinking lines and streaming (docs/reports/R18-STREAM.md). A thought's row is one short line; a reply's
// blocks keep their shape while it streams (steady.ts); its words come at a steady pace (pace.ts).
import { describe, expect, it } from 'vitest';
import { MdStream, parseWhole, type Block } from '../src/lib/markdown/parse';
import { steady } from '../src/lib/markdown/steady';
import { Pace, wordEnd, LAG } from '../src/lib/markdown/pace';
import { atWord, thoughtLine, thoughtParas, thoughtTitle, TITLE_MAX } from '../src/lib/screens/steps/thought';
import { stepLine } from '../src/lib/screens/steps/stepline';
import { reply50k } from './r17-md-speed.test';
import type { Step } from '../src/lib/protocol/types';

const think = (x: Partial<Step>): Step => ({ id: 's1', kind: 'think', state: 'ok', startedAt: 0, ...x }) as Step;

describe('a thought is one short line', () => {
  const long = 'I need to look at how the reader handles a fence that is not closed, because the stream cuts it and '.repeat(8);
  it('says how long it thought when the agent gives no title (Claude, ACP, OpenCode)', () => {
    expect(thoughtLine(think({ ms: 12_400, answer: long })).verb).toBe('Thought for 12s');
    expect(thoughtLine(think({ ms: 4_200, answer: long })).verb).toBe('Thought for 4s');
    expect(thoughtLine(think({ ms: 95_000, answer: long })).verb).toBe('Thought for 1m 35s');
    expect(thoughtLine(think({ ms: 0, detail: long })).verb).toBe('Thought briefly');
    expect(thoughtLine(think({ detail: long })).timed).toBe(true);
    expect(thoughtLine(think({ state: 'running' })).verb).toBe('Thinking');
  });
  it('keeps live tool generation visible without displaying private reasoning', () => {
    const s = think({ state: 'running', title: 'Preparing file · 852 bytes', answer: 'private', detail: 'private' });
    expect(stepLine(s)).toMatchObject({ verb: s.title, note: '' });
    expect(thoughtLine({ ...s, title: undefined }).verb).toBe('Thinking');
  });
  it("uses the agent's own title where it gives one (Codex's bold first line, a heading)", () => {
    expect(thoughtLine(think({ ms: 3000, answer: '**Planning the fix**\n\nI will read the reader first.' }))).toEqual({ verb: 'Planning the fix', timed: false });
    expect(thoughtTitle('## Checking the tests\nThen the rest')).toBe('Checking the tests');
    expect(thoughtTitle('Plain words first, **bold** later')).toBe('');
  });
  it('cuts a long title at a word, never mid-word', () => {
    const t = thoughtTitle('**Investigating why the streaming reader drops trailing whitespace in long paragraphs**');
    expect(t.length).toBeLessThanOrEqual(TITLE_MAX);
    expect(t.endsWith('…')).toBe(true);
    expect('Investigating why the streaming reader drops trailing whitespace'.startsWith(t.slice(0, -1))).toBe(true);
    expect(t.slice(0, -1)).toMatch(/\w$/);
    expect(atWord('short')).toBe('short');
  });
  it('the row never carries the thinking after its words, and its time is in its words', () => {
    const w = stepLine(think({ ms: 12_000, answer: long, detail: long }));
    expect(w.verb).toBe('Thought for 12s');
    expect(w.note).toBe('');
    expect(w.timed).toBe(true);
    expect(w.verb.length).toBeLessThanOrEqual(TITLE_MAX);
  });
  it('opens to the whole thinking in paragraphs, title lines bold', () => {
    const p = thoughtParas('**Reading**\n\nFirst the reader.\nIts tests.\n\n**Fixing**\n\nThen the fix.');
    expect(p).toEqual([
      { v: 'Reading', title: true },
      { v: 'First the reader.\nIts tests.', title: false },
      { v: 'Fixing', title: true },
      { v: 'Then the fix.', title: false },
    ]);
    expect(thoughtParas(long).map((x) => x.v).join('')).toBe(long.trim());
  });
});

describe('steady: the last lines drawn as what they will be', () => {
  it('holds what is only the start of something', () => {
    expect(steady('Words.\n\n| a | b |')).toBe('Words.\n\n');
    expect(steady('Words.\n\n| a | b |\n|--')).toBe('Words.\n\n');
    expect(steady('| a | b |\n|---|---|\n')).toBe('| a | b |\n|---|---|\n');
    expect(steady('| a | b |\n|---|---|\n| 1 | 2')).toBe('| a | b |\n|---|---|\n| 1 | 2');
    expect(steady('Words.\n\n```ts')).toBe('Words.\n\n');
    expect(steady('Words.\n\n``')).toBe('Words.\n\n');
    expect(steady('```ts\nconst a = 1;\n``')).toBe('```ts\nconst a = 1;\n');
    expect(steady('```ts\nconst a = **b')).toBe('```ts\nconst a = **b');
    expect(steady('Words.\n\n-')).toBe('Words.\n\n');
    expect(steady('Words.\n\n12.')).toBe('Words.\n\n');
    expect(steady('Words.\n\n##')).toBe('Words.\n\n');
    expect(steady('Words.\n\n> [!NO')).toBe('Words.\n\n');
  });
  it('closes marks begun on the last line', () => {
    expect(steady('A **bold wor')).toBe('A **bold wor**');
    expect(steady('A `code spa')).toBe('A `code spa`');
    expect(steady('A ~~gone wor')).toBe('A ~~gone wor~~');
    expect(steady('A **bold `co')).toBe('A **bold `co`**');
    expect(steady('A **bold** and `done`')).toBe('A **bold** and `done`');
    expect(steady('A **bold wor ')).toBe('A **bold wor** ');
    expect(steady('Then **')).toBe('Then');
    expect(steady('See [the docs](https://exa')).toBe('See the docs');
    expect(steady('A pic ![alt](pa')).toBe('A pic ');
    expect(steady('- [ ] a task')).toBe('- [ ] a task');
  });
  it('a pipe run of three lines with no delimiter is words, not a table to wait for', () => {
    expect(steady('| one\n| two\n| three')).toBe('| one\n| two\n| three');
  });

  const kinds = (bs: Block[]) => bs.map((b) => `${b.id}:${b.t}`);
  /** How often a block already on screen changed its kind, streaming `text` `step` characters an event. */
  function jumps(text: string, step: number, ended: boolean) {
    const s = new MdStream();
    let prev = new Map<number, string>();
    let n = 0;
    for (let at = step; at < text.length; at += step) {
      const bs = s.update(text.slice(0, at), ended);
      const now = new Map(bs.map((b) => [b.id, b.t] as const));
      // A block drawn last time and drawn again with another kind, or the last block replaced by one of another kind.
      for (const [id, t] of now) if (prev.has(id) && prev.get(id) !== t) n++;
      const lastPrev = [...prev.entries()].at(-1);
      if (lastPrev && !now.has(lastPrev[0])) {
        const same = bs.find((b) => !prev.has(b.id));
        if (same && same.t !== lastPrev[1]) n++;
      }
      prev = now;
    }
    return n;
  }
  it('a 50 KB reply streamed a few characters at a time changes far fewer blocks shape than before', () => {
    const text = reply50k();
    for (const step of [1, 3, 7]) {
      const before = jumps(text.slice(0, 12_000), step, true);
      const after = jumps(text.slice(0, 12_000), step, false);
      console.log(`streamed ${step} chars an event: ${before} shape changes as written, ${after} drawn steady`);
      expect(after).toBeLessThan(before / 3);
    }
  });
  it('the reply reads the same once it has ended', () => {
    const text = reply50k().slice(0, 20_000);
    const s = new MdStream();
    for (let at = 5; at < text.length; at += 5) s.update(text.slice(0, at));
    const end = s.update(text + '\n\n', true).map((b) => b.t);
    expect(end).toEqual(parseWhole(text).map((b) => b.t));
  });
  it('costs little: a 50 KB reply streamed 24 characters an event', () => {
    const text = reply50k();
    const s = new MdStream();
    const t0 = performance.now();
    let n = 0;
    for (let at = 24; at < text.length; at += 24, n++) s.update(text.slice(0, at));
    const per = (performance.now() - t0) / n;
    console.log(`steady stream: ${(per * 1000).toFixed(0)} µs an event`);
    expect(per).toBeLessThan(5);
  });
});

describe('pace: the words at a steady pace', () => {
  function clock() {
    let t = 0;
    let q: FrameRequestCallback[] = [];
    return {
      now: () => t,
      ask: (f: FrameRequestCallback) => (q.push(f), q.length),
      cancel: () => (q = []),
      /** Runs frames for `ms`, 16 ms apart. */
      run(ms: number) {
        for (const end = t + ms; t < end; ) {
          t += 16;
          const fs = q;
          q = [];
          fs.forEach((f) => f(t));
        }
      },
      idle: () => q.length === 0,
    };
  }
  it('draws a burst over time, at word ends, never more than a moment behind', () => {
    const c = clock();
    const drawn: string[] = [];
    const p = new Pace('', (t) => drawn.push(t), c.now, c.ask, c.cancel);
    const words = 'The reader now holds a table until its delimiter row has come, and closes bold words begun on the last line. '.repeat(4);
    let sent = 0;
    // Bursts of 120 characters every 400 ms.
    for (let k = 0; k < 4; k++) {
      sent += 120;
      p.feed(words.slice(0, sent));
      c.run(400);
      expect(sent - p.shown.length).toBeLessThan(120);
    }
    c.run(LAG + 100);
    expect(p.shown).toBe(words.slice(0, sent));
    expect(drawn.length).toBeGreaterThan(20);
    for (const d of drawn.slice(0, -1)) expect(/\s/.test(words[d.length] ?? ' ') || d.length === sent).toBe(true);
    expect(c.idle()).toBe(true);
  });
  it('joins a split word and keeps its leading space with it without losing the final spaces', () => {
    const c = clock();
    const drawn: string[] = [];
    const p = new Pace('', t => drawn.push(t), c.now, c.ask, c.cancel);
    p.feed('Here is a frag');
    c.run(80);
    p.feed('Here is a fragment  ');
    c.run(LAG + 100);
    expect(drawn).not.toContain('Here is a frag');
    expect(p.shown).toBe('Here is a fragment  ');
    expect(c.idle()).toBe(true);
  });
  it('a flood or a change behind what is drawn is drawn at once', () => {
    const c = clock();
    const p = new Pace('', () => {}, c.now, c.ask, c.cancel);
    p.feed('x '.repeat(5000));
    expect(p.shown.length).toBe(10_000);
    p.feed('other words');
    expect(p.shown).toBe('other words');
  });
  it('a reply pouring in a few thousand characters an event is a flood too: each event drawn at once (fixa)', () => {
    const c = clock();
    const p = new Pace('', () => {}, c.now, c.ask, c.cancel);
    let text = '';
    for (let k = 0; k < 5; k++) {
      text += 'The agent writes a very long reply. '.repeat(60);
      p.feed(text);
      expect(p.shown).toBe(text);
      c.run(34);
    }
    // A burst of a few hundred characters is still paced.
    p.feed(text + 'and then a burst of a few hundred characters as agents send them. '.repeat(5));
    expect(p.behind).toBe(true);
  });
  it('once the reply has ended what is left comes sooner', () => {
    const c = clock();
    const p = new Pace('', () => {}, c.now, c.ask, c.cancel);
    p.feed('a few words to begin ');
    c.run(600);
    p.feed('a few words to begin ' + 'and a last burst of words that came with the end '.repeat(3), true);
    c.run(300);
    expect(p.behind).toBe(false);
  });
  it('a step never ends inside a pair of UTF-16 halves', () => {
    const t = 'a😀b';
    expect(wordEnd(t, 2)).toBe(4);
  });
});
