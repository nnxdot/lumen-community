import { expect, it, vi } from 'vitest';
import { ThreadView } from '../src/lib/state/thread.svelte';
import { drawReply, replyMarks, replyParts } from '../src/lib/screens/steps/parts';
import type { Step, ThreadDetail, AgentEntry } from '../src/lib/protocol/types';
it('retains the last 200 lines at every output boundary', () => {
 const view = new ThreadView({} as never,'t');
 view.load({ entries:[{type:'agent',id:'a',steps:[{id:'s',kind:'run'}]}], pending:[],queue:[] } as unknown as ThreadDetail);
 let expected: string[]=[];
 for (const n of [1,199,1,9,200,0,201,10000,3]){
  const lines=Array.from({length:n},(_,i)=>n+'-'+i);
  view.onEvent({event:'step.output',seq:1,data:{threadId:'t',entryId:'a',stepId:'s',lines}});
  expected=expected.concat(lines).slice(-200);
  expect((view.entries[0] as AgentEntry).steps[0].output).toEqual(expected);
 }
});
it('updates repeated positions across fence closure and rewrites',()=>{
 const steps=Array.from({length:300},(_,i)=>({id:'s'+i,kind:'run',textAt:6})) as Step[];
 const plan={has:true,at:6},m=replyMarks(steps,plan);
 for(const text of ['~~~js\nx','~~~js\nx\n~~~\ny','hello😀world','', 'abc']){
  const got=drawReply(text,m);
  expect(got).toEqual(replyParts(text,steps,plan));
  expect(got?.find(p=>p.k==='steps')?.steps).toHaveLength(300);
  if(text.endsWith('~~~\ny'))expect(got?.at(-1)).toMatchObject({k:'text',text:'y'});
 }
});

it('keeps absolute entry positions through paging, appending, refreshing and trimming', async () => {
  const entry = (n: number): AgentEntry => ({ type: 'agent', id: 'a'+n, at:n, agentId:'fake', state:'working', text: String(n), steps: [] });
  const details = (...ns: number[]) => ({ entries: ns.map(entry), pending: [], queue: [], more: true } as unknown as ThreadDetail);
  const pages = [details(1,2), details(0,1)];
  const v = new ThreadView({engine:{call:async () => pages.shift()}} as never, 't');
  v.load(details(3,4));
  await v.loadOlder();
  await v.loadOlder();
  const append = (n: number) => v.onEvent({event:'entry.text',seq:1,data:{threadId:'t',entryId:'a'+n,append:'!'}});
  v.onEvent({event:'entry',seq:1,data:{threadId:'t',entry:entry(5)}});
  [0,1,2,3,4,5].forEach(append);
  expect(v.entries.map(e => (e as AgentEntry).text)).toEqual(['0!','1!','2!','3!','4!','5!']);
  v.refresh(details(4,5,6));
  v.trim(3);
  append(4);
  append(0);
  expect(v.entries.map(e => (e as AgentEntry).text)).toEqual(['4!','5','6']);
});

import { fileHints } from '../src/lib/screens/thread/poprefs';
it('distinguishes file names across neighbouring projects', () => {
  const h = fileHints(['app/src/main.ts','tests/src/main.ts','app/src/index.ts','readme.md'].map(label=>({label,kind:'file'})));
  expect(h.get('app/src/main.ts')).toEqual({name:'main.ts',parent:'app/src'});
  expect(h.get('tests/src/main.ts')?.parent).toBe('tests/src');
  expect(h.get('readme.md')?.parent).toBe('');
});

it('delivers queued shell events in order between single events and connection changes', async () => {
  let deliver!: (frame: unknown) => void;
  vi.doMock('@tauri-apps/api/core', () => ({ Channel: class {} }));
  vi.doMock('../src/lib/shell/invoke', () => ({
    invoke: async (_: string, { channel }: { channel: { onmessage: typeof deliver } }) => {
      deliver = channel.onmessage;
    }
  }));
  try {
    const { TauriEngine } = await import('../src/lib/engine/tauri');
    const client = new TauriEngine();
    const seen: (number | string)[] = [];
    client.onStatus(status => seen.push(status));
    client.listen(event => seen.push(event.seq));
    await vi.waitFor(() => expect(deliver).toBeTypeOf('function'));
    deliver({ status: 'open' });
    deliver({ seq: 1, event: 'entry.text', data: {} });
    deliver(Array.from({ length: 16 }, (_, i) => ({ event: 'shell', seq: i + 2, data: {} })));
    deliver({ seq: 18, event: 'step.output', data: {} });
    client.close();
    expect(seen).toEqual(['open', ...Array.from({ length: 18 }, (_, i) => i + 1), 'closed']);
  } finally {
    vi.doUnmock('@tauri-apps/api/core');
    vi.doUnmock('../src/lib/shell/invoke');
  }
});

import { App } from '../src/lib/state/app.svelte';
import { world } from '../src/lib/engine/mock/sets';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { EngineError } from '../src/lib/protocol/types';

it('opens a large linked thread in pages, retries a dropped link, and keeps history on reconnect', async () => {
  const data = world('demo');
  data.machines.push({ id: 'linked', self: false, online: true, name: 'Test', os: 'mac' });
  const t = data.threads[0];
  t.shell.machineId = 'linked';
  t.entries = Array.from({ length: 68 }, (_, i) => ({
    type: 'user' as const, id: 'e' + i, at: i, text: 'x'.repeat(82_000)
  }));
  const engine = new MockEngine(data, { still: true, speed: 0 });
  const app = new App(engine);
  try {
    app.layout = 'phone'; // Don't auto-select the first thread before installing the failing transport.
    await app.connect();
    app.layout = 'computer';
    app.sel = t.shell.id;
    const original = engine.threadOpen.bind(engine);
    const calls = vi.spyOn(engine, 'threadOpen').mockImplementation(async params => {
      const detail = await original(params);
      if (JSON.stringify(detail).length > 4 * 1024 * 1024) throw new Error('oversized linked reply');
      return detail;
    });
    calls.mockRejectedValueOnce(new EngineError('unavailable', 'The link to that computer dropped before it answered.'));
    await app.showSelected();
    const v = app.detail!;
    expect(v.error).toBe(true);
    await app.showSelected(true);
    expect(v.error).toBe(false);
    expect(v.loaded).toBe(true);
    expect(v.entries).toHaveLength(16);
    for (let n = 0; n < 4; n++) await v.loadOlder();
    expect(v.more).toBe(false);
    expect(v.entries.map(e => e.id)).toEqual(t.entries.map(e => e.id));
    await app.showSelected(true);
    expect(v.entries).toHaveLength(68);
    await app.showSelected(true, 68);
    expect(v.entries.map(e => e.id)).toEqual(t.entries.map(e => e.id));
    expect(calls.mock.calls.map(([args]) => args.limit)).toEqual([16, 16, 16, 16]);
  } finally {
    app.dispose();
  }
});
