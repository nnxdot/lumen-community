// Round 14, lane r14-thread (docs/reports/R14-THREAD.md): a question answered with one press (25), against the
// MockEngine: a number answers a single question at once; on a card of several, a question that takes one answer goes
// on with one press and the last sends every answer; a question that takes any that apply still waits for Next. And
// the words under the choices and on the context ring.
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { cards } from '../src/lib/engine/mock/cards';
import { App } from '../src/lib/state/app.svelte';
import { cardOf, choose, pickKey } from '../src/lib/screens/cards/qstate.svelte';
import { WC14 } from '../src/lib/screens/compose/words-r14';
import type * as P from '../src/lib/protocol/types';

const until = async (f: () => boolean, ms = 3000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 2));
    flushSync();
  }
};
async function app(set: 'demo' | 'cards') {
  const e = new MockEngine(set === 'cards' ? cards(Date.now()) : world(set), { still: true, speed: 0 });
  const sent: unknown[] = [];
  const answer = e.pendingAnswer.bind(e);
  e.pendingAnswer = (p: Parameters<typeof answer>[0]) => {
    sent.push(p);
    return answer(p);
  };
  const a = new App(e);
  await a.connect();
  flushSync();
  return { a, sent };
}
const open = async (a: App, id: string) => {
  a.select(id, 'thread');
  await until(() => a.detail?.id === id && !!a.detail.loaded);
};

describe('a question answered with one press', () => {
  it('2 answers the single question at once with its second choice', async () => {
    const { a, sent } = await app('demo');
    await open(a, 't-later');
    a.pick(1);
    await until(() => sent.length > 0 && !!a.answers.get('t-later'));
    expect(sent[0]).toMatchObject({ id: 'pq-later', choiceId: 'c2' });
    expect(a.answers.get('t-later')?.text).toMatch(/Move it into the send menu/);
  });

  it('a number past the choices does nothing', async () => {
    const { a, sent } = await app('demo');
    await open(a, 't-later');
    a.pick(5);
    await new Promise((r) => setTimeout(r, 30));
    expect(sent.length).toBe(0);
    expect(a.answers.get('t-later')).toBeUndefined();
  });

  it('on a card: any that apply waits; a question that takes one goes on, and the last sends every answer', async () => {
    const { a, sent } = await app('cards');
    await open(a, 't-qs');
    const pd = a.detail!.pending.find((p) => p.type === 'question') as P.QuestionPending;
    pickKey(pd, 0, a, 't-qs');
    pickKey(pd, 2, a, 't-qs');
    expect(cardOf(pd).page).toBe(0);
    expect(cardOf(pd).picks[0]).toEqual(['c1', 'c3']);
    await a.answer();
    expect(cardOf(pd).page).toBe(1);
    await choose(a, 't-qs', pd, 1, 'b2');
    await until(() => sent.length > 0);
    expect(sent[0]).toMatchObject({ id: 'pq-qs', answers: [{ choiceIds: ['c1', 'c3'] }, { choiceIds: ['b2'] }] });
  });
});

describe('the words', () => {
  it('say how to answer, by click or by tap', () => {
    expect(WC14.howClick(2, true)).toBe('Click a choice, or press Ctrl+Shift+1–2. Or answer in your own words below.');
    expect(WC14.howClick(4, false)).toBe('Click a choice, or press Ctrl+Shift+1–4.');
    expect(WC14.howClick(12, true)).toBe('Click a choice. Or answer in your own words below.');
    expect(WC14.howTap(true)).toBe('Tap a choice. Or answer in your own words below.');
    expect(WC14.ownWords('Muse')).toBe('Or tell Muse in your own words…');
    expect(WC14.contextUsed(41)).toBe('41% of the context used');
  });
});
