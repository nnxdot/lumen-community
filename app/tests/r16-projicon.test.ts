// Round 16, lane projicon (docs/reports/R16-PROJICON.md): the calls Settings → Projects makes for a project's colour,
// picture, mark and look in the folder, and what is said when one is refused, finds no connection or gets no answer.
import { describe, expect, it } from 'vitest';
import { EngineError } from '../src/lib/protocol/types';
import { NO_ANSWER_MS, ProjectAsks, SLOW_MS, why, type AskMethod } from '../src/lib/screens/settings/project-ask.svelte';
import { WPA } from '../src/lib/screens/settings/words-project-ask';

/** A clock of the test's own: timers fire only when told to. */
function clock() {
  let now = 0;
  const timers: { at: number; fn: () => void; on: boolean }[] = [];
  return {
    later(fn: () => void, ms: number) {
      const t = { at: now + ms, fn, on: true };
      timers.push(t);
      return () => void (t.on = false);
    },
    async go(ms: number) {
      now += ms;
      for (const t of timers.filter((t) => t.on && t.at <= now)) {
        t.on = false;
        t.fn();
      }
      await Promise.resolve();
    },
    live: () => timers.filter((t) => t.on).length,
  };
}
/** An engine whose answers the test gives. */
function engine() {
  const calls: { method: AskMethod; params: Record<string, unknown>; ok: (v?: unknown) => void; no: (e: unknown) => void }[] = [];
  return {
    calls,
    call(method: AskMethod, params: Record<string, unknown>) {
      return new Promise<unknown>((ok, no) => calls.push({ method, params, ok, no }));
    },
  };
}
const flush = () => new Promise((r) => setTimeout(r, 0));

describe('a project look asked of the engine (lane projicon)', () => {
  it('a colour is asked as project.update with the project and the colour; a yes leaves no note and no timer', async () => {
    const c = clock();
    const e = engine();
    const a = new ProjectAsks({ call: e.call, who: () => WPA.engine, later: c.later });
    const done = a.ask('p1', { kind: 'colour', method: 'project.update', params: { id: 'p1', color: '#7c3aed' } });
    expect(e.calls.map((x) => [x.method, x.params])).toEqual([['project.update', { id: 'p1', color: '#7c3aed' }]]);
    expect(a.now.get('p1')?.state).toBe('sending');
    e.calls[0].ok({});
    expect(await done).toBe(true);
    expect(a.now.has('p1')).toBe(false);
    expect(c.live()).toBe(0);
  });

  it('an engine that never answers: "waiting" after a moment, then the failure in words with Try again', async () => {
    const c = clock();
    const e = engine();
    const a = new ProjectAsks({ call: e.call, who: () => WPA.engine, later: c.later });
    let result: boolean | null = null;
    void a.ask('p1', { kind: 'colour', method: 'project.update', params: { id: 'p1', color: '#2563eb' } }).then((r) => (result = r));
    await c.go(SLOW_MS);
    expect(a.now.get('p1')).toMatchObject({ state: 'slow', text: WPA.waiting(WPA.engine) });
    await c.go(NO_ANSWER_MS - SLOW_MS);
    await flush();
    expect(result).toBe(false);
    expect(a.now.get('p1')).toMatchObject({ state: 'failed', again: true, text: `${WPA.colour} Lumen's engine didn't answer in 10 seconds.` });
    expect(c.live()).toBe(0);
    // Try again sends the same call.
    const again = a.again('p1');
    expect(e.calls.length).toBe(2);
    expect(e.calls[1].params).toEqual({ id: 'p1', color: '#2563eb' });
    e.calls[1].ok({});
    expect(await again).toBe(true);
    expect(a.now.has('p1')).toBe(false);
  });

  it('a late yes clears the failure: the engine did it after all', async () => {
    const c = clock();
    const e = engine();
    const a = new ProjectAsks({ call: e.call, who: () => 'Mac mini', later: c.later });
    void a.ask('p1', { kind: 'mark', method: 'project.iconSet', params: { id: 'p1', letter: true } });
    await c.go(NO_ANSWER_MS);
    expect(a.now.get('p1')?.text).toBe(`${WPA.mark} Mac mini didn't answer in 10 seconds.`);
    e.calls[0].ok({});
    await flush();
    expect(a.now.has('p1')).toBe(false);
  });

  it('an older call answering late does not clear the note of a newer one', async () => {
    const c = clock();
    const e = engine();
    const a = new ProjectAsks({ call: e.call, who: () => WPA.engine, later: c.later });
    void a.ask('p1', { kind: 'colour', method: 'project.update', params: { id: 'p1', color: '#2563eb' } });
    void a.ask('p1', { kind: 'colour', method: 'project.update', params: { id: 'p1', color: '#be185d' } });
    e.calls[1].no(new EngineError('internal', 'disconnected'));
    await flush();
    e.calls[0].ok({});
    await flush();
    expect(a.now.get('p1')).toMatchObject({ state: 'failed', params: { color: '#be185d' }, again: true, text: `${WPA.colour} ${WPA.notConnected(WPA.engine)}` });
  });

  it('a refused picture keeps the engine\'s words, with no Try again; a project gone says so', async () => {
    const e = engine();
    const a = new ProjectAsks({ call: e.call, who: () => WPA.engine, later: clock().later });
    const r = a.ask('p1', { kind: 'picture', method: 'project.iconSet', params: { id: 'p1', path: 'B:\\Steam\\steamapps\\common\\DEMO\\notes.txt' } });
    e.calls[0].no(new EngineError('bad-request', 'an icon is a PNG, ICO, SVG, JPEG or WebP file'));
    expect(await r).toBe(false);
    expect(a.now.get('p1')).toMatchObject({ state: 'failed', again: false, refused: 'an icon is a PNG, ICO, SVG, JPEG or WebP file', text: `${WPA.picture} An icon is a PNG, ICO, SVG, JPEG or WebP file.` });
    // The path goes to the engine exactly as the picker gave it, backslashes and drive letter and all.
    expect(e.calls[0].params.path).toBe('B:\\Steam\\steamapps\\common\\DEMO\\notes.txt');
    expect(why(new EngineError('not-found', 'no such project'), WPA.engine)).toEqual({ text: WPA.gone, again: false });
    expect(why(new Error('boom'), WPA.engine)).toEqual({ text: WPA.failed, again: true });
    a.dismiss('p1');
    expect(a.now.has('p1')).toBe(false);
  });

  it('a call that throws at once is a failure said in words, not an uncaught error', async () => {
    const a = new ProjectAsks({ call: () => { throw new EngineError('internal', 'closed'); }, who: () => WPA.engine, later: clock().later });
    expect(await a.ask('p1', { kind: 'look', method: 'project.iconSet', params: { id: 'p1' } })).toBe(false);
    expect(a.now.get('p1')?.text).toBe(`${WPA.look} ${WPA.notConnected(WPA.engine)}`);
  });
});
