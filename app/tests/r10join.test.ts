// Round 10, the join (docs/reports/R10-JOIN.md): on a computer an answer given in the chat on screen shows no toast,
// because its quiet record in the chat already says it; an answer given while that thread's conversation is not on
// screen keeps its toast. On the stand-in engine (engine/mock).
import { describe, expect, it } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { denyWith } from '../src/lib/state/cards-req.svelte';

const until = async (f: () => boolean, ms = 3000) => {
  const t = Date.now();
  while (!f()) {
    if (Date.now() - t > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 5));
  }
};
/** Read through a call, so TypeScript does not keep the null it was just set to. */
const said = (a: App) => a.toast?.text;
async function opened(id = 't-relay') {
  const e = new MockEngine(world('demo'), { still: true, speed: 0 });
  const a = new App(e);
  await a.connect();
  a.select(id);
  await until(() => a.detail?.id === id && !!a.detail.loaded);
  return { a, e };
}

describe('the toast after an answer (computer)', () => {
  it('Allow in the chat on screen: no toast, and the answer is kept for its record', async () => {
    const { a } = await opened();
    a.chat = 't-relay';
    a.toast = null;
    await a.allow('once');
    expect(a.answers.get('t-relay')?.text).toMatch(/^Allowed once/);
    expect(a.toast).toBeNull();
  });
  it('Deny in the chat on screen, and Deny with words: no toast', async () => {
    const { a } = await opened();
    a.chat = 't-relay';
    a.toast = null;
    await a.deny();
    expect(a.answers.get('t-relay')?.kind).toBe('request');
    expect(a.toast).toBeNull();
    const b = await opened();
    b.a.chat = 't-relay';
    b.a.toast = null;
    await denyWith(b.a, 't-relay', b.a.detail!.pending[0] as never, 'Run the tests first');
    expect(b.a.answers.get('t-relay')?.quiet).toBe(true);
    expect(b.a.toast).toBeNull();
  });
  it('a question answered in the chat on screen: no toast', async () => {
    const { a } = await opened('t-later');
    a.chat = 't-later';
    a.toast = null;
    const pd = a.detail!.pending[0];
    expect(pd?.type).toBe('question');
    expect(await a.answer(pd!.type === 'question' ? pd.choices[0].id : undefined)).toBe(true);
    expect(a.toast).toBeNull();
  });
  it('answered with its conversation not on screen (another thread\'s, or none yet): the toast says it', async () => {
    const { a } = await opened();
    a.chat = null;
    a.toast = null;
    await a.allow('once');
    expect(said(a)).toMatch(/^Allowed once/);
    const b = await opened();
    b.a.chat = 't-later';
    b.a.toast = null;
    await b.a.deny();
    expect(said(b.a)).toMatch(/^Denied/);
  });
  it('a phone and the Fold keep saying it on their own page, with no toast, as before', async () => {
    const { a } = await opened();
    a.setLayout('fold');
    a.chat = null;
    a.toast = null;
    await a.allow('once');
    expect(a.answers.get('t-relay')?.text).toMatch(/^Allowed once/);
    expect(a.toast).toBeNull();
  });
});
