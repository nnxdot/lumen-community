import { expect, it, vi } from 'vitest';
import type { EventFrame, Step, ThreadDetail, ThreadShell } from '../src/lib/protocol/types';
import type { App } from '../src/lib/state/app.svelte';
import { Sides } from '../src/lib/screens/side/side.svelte';
import { activeHelpers, panelHelpers, replyWait } from '../src/lib/screens/steps/helper-wait';
import { THREAD_TAIL } from '../src/lib/state/thread-keep';
import { WS } from '../src/lib/words-steps';

const helper = (id: string) => ({
  id, run: 'working', createdAt: 100, title: id, sideOf: { threadId: 'main', kind: 'helper', entryId: 'earlier' },
}) as ThreadShell;
const snapshot = (text: string): ThreadDetail => ({
  shell: helper('a'), entries: [{ type: 'agent', id: 'reply', agentId: 'codex', at: 1, text, steps: [], state: 'working' }],
  queue: [], pending: [], draft: '',
});
function setup() {
  let emit!: (event: EventFrame) => void;
  const engine = {
    listen(fn: typeof emit) { emit = fn; return () => {}; },
    onStatus: () => () => {},
    threadOpen: vi.fn<() => Promise<ThreadDetail>>(),
    threadClose: vi.fn(async () => {}),
    call: vi.fn(async () => ({ sides: [helper('a')] })),
  };
  const showSelected = vi.fn();
  const sides = new Sides({ engine, showSelected, has: () => true } as unknown as App);
  return { engine, emit, sides, showSelected };
}

it('retries a failed card on pane open, shares its subscription and streams only that helper', async () => {
  const { sides, engine, emit } = setup();
  engine.threadOpen.mockRejectedValueOnce(new Error('not found')).mockResolvedValueOnce(snapshot('here'));
  const card = sides.hold('a');
  await vi.waitFor(() => expect(card.error).toBe(true));
  const pane = sides.hold('a');
  expect(pane).toBe(card);
  expect(pane.error).toBe(false);
  expect(engine.threadOpen).toHaveBeenLastCalledWith({ id: 'a', limit: THREAD_TAIL, compact: true });
  await vi.waitFor(() => expect(pane.loaded).toBe(true));
  for (const threadId of ['main', 'a']) {
    emit({ event: 'entry.text', seq: 1, data: { threadId, entryId: 'reply', append: '!' } });
  }
  expect(pane.lastAgent?.text).toBe('here!');
  sides.release('a');
  expect(engine.threadClose).not.toHaveBeenCalled();
  sides.release('a');
  expect(engine.threadClose).toHaveBeenCalledOnce();
});

it('keeps the newer helper snapshot across overlapping resets and never reloads the main selection', async () => {
  const { sides, engine, emit, showSelected } = setup();
  let finish!: (d: ThreadDetail) => void;
  engine.threadOpen.mockResolvedValueOnce(snapshot('initial')).mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }))
    .mockResolvedValueOnce(snapshot('new'));
  const v = sides.hold('a');
  await vi.waitFor(() => expect(v.loaded).toBe(true));
  for (const seq of [1, 2]) emit({ event: 'entries.reset', seq, data: { threadId: 'a' } });
  await vi.waitFor(() => expect(v.lastAgent?.text).toBe('new'));
  finish(snapshot('stale'));
  await Promise.resolve();
  expect(v.lastAgent?.text).toBe('new');
  expect(showSelected).not.toHaveBeenCalled();
});

it('reindexes a linked helper after its owner resets and offers a single retry on failure', async () => {
  const { sides, engine, emit } = setup();
  sides.load('main');
  await vi.waitFor(() => expect(sides.shell('a')).toBeDefined());
  engine.threadOpen.mockResolvedValueOnce(snapshot('first')).mockRejectedValueOnce(new Error('offline')).mockResolvedValueOnce(snapshot('back'));
  const v = sides.hold('a');
  await vi.waitFor(() => expect(v.loaded).toBe(true));
  emit({ event: 'entries.reset', seq: 2, data: { threadId: 'main' } });
  await vi.waitFor(() => expect(v.error).toBe(true));
  expect(engine.call).toHaveBeenCalledTimes(2);
  expect(v.lastAgent?.text).toBe('first');
  sides.retry('a');
  sides.retry('a');
  await vi.waitFor(() => expect(v.lastAgent?.text).toBe('back'));
  expect(engine.threadOpen).toHaveBeenCalledTimes(3);
});

it('keeps the time and count through main activity, then clears when the last helper ends', () => {
  const main = { id: 'main', run: 'working' } as ThreadShell;
  const steps: Step[] = [
    { id: '1', kind: 'agent', thread: 'a', startedAt: 300, state: 'running' },
    { id: '2', kind: 'agent', startedAt: 400, state: 'running' },
    { id: 'child', kind: 'agent', parent: '2', startedAt: 500, state: 'running' },
    { id: 'tool', kind: 'run', startedAt: 600, state: 'running' },
  ];
  const active = activeHelpers(steps, [], [helper('a'), helper('older')]);
  const initial = replyWait({ ...main, waitingOn: { since: 1000, agents: 3 } }, active);
  const during = replyWait(main, active, initial);
  expect(WS.waiting(during!)).toBe('Waiting on 3 sub-agents');
  expect(during?.since).toBe(1000);
  const fewer = replyWait({ ...main, waitingOn: { since: 4100, agents: 1 } }, active.slice(1, 2), during);
  expect(fewer).toEqual({ agents: 1, since: 1000 });
  expect(replyWait(main, [], fewer)).toBeUndefined();
  expect(replyWait({ ...main, run: 'idle' }, active, during)).toBeUndefined();
  const command = { since: 5000, commands: 1, what: 'test' };
  expect(replyWait({ ...main, waitingOn: command }, active)).toEqual(command);
});

it.each([false, true])('refreshes a shared empty snapshot when the helper pane opens (placeholder %s)', async placeholder => {
  const { sides, engine } = setup();
  engine.threadOpen.mockResolvedValueOnce(placeholder ? snapshot('') : { ...snapshot(''), entries: [] }).mockResolvedValueOnce(snapshot('live'));
  const card = sides.hold('a');
  await vi.waitFor(() => expect(card.loaded).toBe(true));
  const pane = sides.hold('a', true);
  expect(pane).toBe(card);
  await vi.waitFor(() => expect(pane.lastAgent?.text).toBe('live'));
  expect(engine.threadOpen).toHaveBeenCalledTimes(2);
});

it('recovers a missing helper reply once without duplicating deltas', async () => {
  const { sides, engine, emit } = setup();
  engine.threadOpen.mockResolvedValueOnce({ ...snapshot(''), entries: [] }).mockResolvedValueOnce(snapshot('live!'));
  const v = sides.hold('a');
  await vi.waitFor(() => expect(v.loaded).toBe(true));
  for (const seq of [1,2]) emit({ event:'entry.text', seq, data:{ threadId:'a', entryId:'reply', append:'!' } });
  await vi.waitFor(() => expect(v.lastAgent?.text).toBe('live!'));
  expect(engine.threadOpen).toHaveBeenCalledTimes(2);
});

it('keeps the opened helper when a slower initial side list arrives empty', async () => {
  const { sides, engine } = setup();
  const old = Promise.withResolvers<{ sides: ThreadShell[] }>();
  engine.call.mockImplementationOnce(() => old.promise);
  sides.load('main');
  engine.threadOpen.mockResolvedValueOnce(snapshot('live'));
  const v = sides.hold('a', true);
  await vi.waitFor(() => expect(v.loaded).toBe(true));
  old.resolve({ sides: [] });
  await old.promise;
  expect(sides.shell('a')?.id).toBe('a');
});

it('reacquires a missing side identity even when a card already has a reply', async () => {
  const { sides, engine } = setup();
  engine.threadOpen.mockResolvedValueOnce(snapshot('first')).mockResolvedValueOnce(snapshot('reopened'));
  const card = sides.hold('a');
  await vi.waitFor(() => expect(card.loaded).toBe(true));
  sides.byOwner.clear();
  sides.hold('a', true);
  await vi.waitFor(() => expect(sides.shell('a')?.id).toBe('a'));
  expect(card.lastAgent?.text).toBe('reopened');
});

it('drops stale running cards and counts after a steer split, without losing another helper or a command', () => {
  const steps: Step[] = [{ id:'card', thread:'a', kind:'agent', state:'running', startedAt:100 }];
  const sides = [{...helper('a'),run:'idle' as const}];
  const main = {id:'main',run:'working',waitingOn:{since:10,agents:1}} as ThreadShell;
  expect(activeHelpers(steps,[],sides)).toEqual([]);
  expect(replyWait(main,[],main.waitingOn,{steps,sides})).toBeUndefined();
  const another = [...sides, helper('b')];
  const active = activeHelpers(steps,[],another);
  expect(active.map(s=>s.thread)).toEqual(['b']);
  expect(replyWait(main,active,main.waitingOn,{steps,sides:another})?.agents).toBe(1);
  expect(replyWait({...main,waitingOn:{since:10,agents:1,commands:1,what:'build'}},[],undefined,{steps,sides}))
    .toMatchObject({agents:0,commands:1,what:'build'});
});

it('shows remote helpers across follow-ups and lets a terminal update supersede an older card', () => {
  const remote = { id:'pc', kind:'agent', startedAt:3, state:'running',
    remote:{threadId:'peer', state:'working'} } as Step;
  const entries = [{type:'agent' as const, id:'earlier', agentId:'codex', at:1, text:'', state:'done' as const, steps:[remote]}];
  expect(panelHelpers([], entries, [])).toEqual([remote]);
  expect(panelHelpers([remote], entries, [])).toEqual([remote]);
  expect(panelHelpers([{...remote,state:'stopped'}], entries, [])).toEqual([]);
  expect(activeHelpers([remote], entries, [])).toEqual([]);
});
