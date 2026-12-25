import { it, expect, vi, afterEach } from 'vitest';
import type { App } from '../src/lib/state/app.svelte';
import type { ThreadShell, QuestionPending } from '../src/lib/protocol/types';
import { answerWithFiles, cardOf, submit, setWords } from '../src/lib/screens/cards/qstate.svelte';
import { enabled, watchIdle, observeIdle, eligible } from '../src/lib/screens/compose/idle-compact.svelte';
import { receiveFiles } from '../src/lib/addons-phone/incoming';

afterEach(()=>{enabled.codex=false; vi.useRealTimers(); vi.unstubAllGlobals()});
function testApp(){
  const shell={id:'one',agentId:'codex',machineId:'here',updatedAt:1,context:{size:100,used:85},attention:{kind:'none'},run:'idle'} as ThreadShell;
  const engine={pendingAnswer:vi.fn(),call:vi.fn(async()=>({resumable:true}))};
  const app={shells:new Map([['one',shell]]),engine,keptContext:new Map(),has:()=>true,isBot:()=>false,
    info:{machineId:'here'},status:'open',toldAnswer:vi.fn(),warn:vi.fn(),fail:vi.fn(),agentName:()=> 'Test',
    answers:new Map()} as unknown as App;
  return {app,shell,engine};
}
it('background work only runs after opt-in and an idle interval, once at the same usage',async()=>{
  vi.useFakeTimers();vi.stubGlobal('document',{hidden:false});
  const {app,shell,engine}=testApp();
  expect(watchIdle(app)).toBeUndefined();
  enabled.codex=true;
  const stop=watchIdle(app);
  observeIdle(app,'one',true);
  await vi.advanceTimersByTimeAsync(120000);
  expect(engine.call).not.toHaveBeenCalled();
  observeIdle(app,'one',false);
  await vi.advanceTimersByTimeAsync(89000);
  expect(engine.call).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(160000);
  expect(engine.call.mock.calls).toEqual([['thread.context',{id:'one',action:'get'}],['thread.context',{id:'one',action:'compact'}]]);
  stop?.();
  expect(eligible({...shell,queued:1})).toBe(false);
  expect(eligible({...shell,run:'working'})).toBe(false);
});
it('never compacts if a turn starts during the resumability check',async()=>{
  vi.useFakeTimers();vi.stubGlobal('document',{hidden:false});
  const {app,shell,engine}=testApp();
  enabled.codex=true;
  const stop=watchIdle(app);
  engine.call.mockImplementationOnce(async()=>{shell.run='working';return {resumable:true}});
  shell.id='race';app.shells.set(shell.id,shell);
  observeIdle(app,shell.id,false);
  await vi.advanceTimersByTimeAsync(120000);
  stop?.();
  expect(engine.call).toHaveBeenCalledTimes(1);
});
it('binds files to the right part and keeps them after a failed answer',async()=>{
  const {app,engine}=testApp();
  const pd={id:'test41',type:'question',allowText:true,more:[{allowText:true}]} as QuestionPending;
  expect(await answerWithFiles(app,'one',pd,'First',['image'])).toBe(true);
  expect(cardOf(pd).page).toBe(1);
  expect(engine.pendingAnswer).not.toHaveBeenCalled();
  engine.pendingAnswer.mockRejectedValueOnce(new Error('offline'));
  setWords(pd,1,'Second');
  expect(await submit(app,'one',pd)).toBe(false);
  expect(await submit(app,'one',pd)).toBe(true);
  expect(engine.pendingAnswer).toHaveBeenLastCalledWith({id:'test41',attachments:['image'],fileCounts:[1,0],fileAnswers:[{text:'First'},{text:'Second'}]});
  expect(cardOf(pd).files).toBeUndefined();
});
it('checks binary share envelopes and rejects partial or invalid transfers',async()=>{
  const port={onmessage:null as ((e:MessageEvent)=>void)|null,postMessage:vi.fn()};
  const send=(data:unknown)=>port.onmessage?.({data} as MessageEvent);
  const packet=(name:string)=>new TextEncoder().encode(JSON.stringify({type:'application/pdf',name})+'\n%PDF-').buffer;
  const got=receiveFiles('token',port);
  send(packet('notes.pdf')); send('done');
  expect(port.postMessage).toHaveBeenCalledWith('token');
  const files=await got;
  expect(files[0].name).toBe('notes.pdf');
  expect(await files[0].text()).toBe('%PDF-');
  expect(port.onmessage).toBeNull();
  const bad=receiveFiles('other',port);
  send(packet('other.pdf'));send(packet('../bad.pdf'));
  await expect(bad).rejects.toThrow();
});

it.each(['antigravity','opencode','pi','devin','acp:custom'])('requires a live compact capability and opt-in for %s', async agentId=>{
  vi.useFakeTimers();vi.stubGlobal('document',{hidden:false});
  const {app,shell,engine}=testApp();
  shell.agentId=agentId;
  shell.canCompact=false;
  enabled[agentId]=true;
  const stop=watchIdle(app);
  try {
    observeIdle(app,'one',false);
    await vi.advanceTimersByTimeAsync(120000);
    expect(engine.call).not.toHaveBeenCalled();
    shell.canCompact=true;
    enabled[agentId]=false;
    observeIdle(app,'one',false);
    await vi.advanceTimersByTimeAsync(120000);
    expect(engine.call).not.toHaveBeenCalled();
    enabled[agentId]=true;
    observeIdle(app,'one',false);
    await vi.advanceTimersByTimeAsync(200000);
    expect(engine.call.mock.calls).toEqual([['thread.context',{id:'one',action:'get'}],['thread.context',{id:'one',action:'compact'}]]);
  } finally { stop?.();delete enabled[agentId]; }
});
