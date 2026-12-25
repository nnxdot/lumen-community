import {it,expect} from 'vitest';
import {active,habits,insights,watches,coordinate,repeatedFailure} from '../src/lib/bots/insights';
import {brief,diagnose,quotaSwitch} from '../src/lib/continuity/thread';
import {highlights} from '../src/lib/voice/calls';
import {changed,feedback} from '../src/lib/preview/compare';
import type {ThreadShell,AgentEntry,BotWatch} from '../src/lib/protocol/types';
const now=Date.now();
const s={id:'a',projectId:'p',agentId:'codex',machineId:'pc',queued:0,run:'failed',updatedAt:now,attention:{kind:'failure',detail:'failed to build'}} as ThreadShell;
const failure={id:'2',at:now,type:'agent',steps:[],text:'',agentId:'codex',state:'failed',failureKind:'limit'} as AgentEntry;
it('only switches on a fresh limit failure from the chosen agent',()=>{
  expect(quotaSwitch(s,[failure],'codex')).toBe(true);
  expect(quotaSwitch(s,[failure],'codex','2')).toBe(false);
  expect(quotaSwitch(s,[failure],'claude')).toBe(false);
  for (const overrides of [{queued:1},{run:'waiting' as const},{archived:true},{done:true}])
    expect(quotaSwitch({...s,...overrides},[failure],'codex')).toBe(false);
  expect(quotaSwitch(s,[{...failure,failureKind:'offline'}],'codex')).toBe(false);
});
it('disconnection takes precedence over stale statuses',()=>{
  expect(diagnose(s,[failure],false)[0]).toBe('Disconnected');
  expect(diagnose(s,[failure],true)[0]).toBe('Usage limit reached');
  expect(diagnose({...s,run:'working',quietSince:now},[],true)[0]).toBe('No recent output');
});
it('limits the preview without dropping files from the original history',()=>{
  const a={id:'x',kind:'image' as const,name:'file.png',mime:'image/png',size:5};
  const e={type:'user' as const,id:'y',at:now,text:'a'.repeat(2000),attachments:[a]};
  const out=brief(Array(20).fill(e));
  expect(out.length).toBe(12); expect(out[0].files).toEqual(['file.png']);
  expect(e.text.length).toBe(2000);
});
it('matches same project and computer only and hides inactive threads',()=>{
  const other={...s,id:'b'};
  expect(insights([s,other],[],now)[0].threads).toHaveLength(2);
  for (const swap of [{machineId:'b'},{projectId:'b'},{done:true},{snoozedUntil:now+1},{archived:true}])
    expect(insights([s,{...other,...swap}],[],now)).toEqual([]);
  expect(active([s,{...s,done:true}],now)).toEqual([s]);
  expect(watches(s,{scope:'projects',projectIds:['x']} as BotWatch)).toBeFalsy();
});
it('uses majority usage rather than a one-off agent selection',()=>{
  const list=['1','2','3'].map(id=>({...s,id}));
  expect(habits(list,now)[0].count).toBe(3);
  expect(habits(list.slice(1),now)).toEqual([]);
  expect(habits([...list,...list.map(e=>({...e,agentId:'claude'}))],now)).toEqual([]);
});
it('names both thread IDs and separates owner instructions',()=>{
  const task=coordinate('source','dest','Review');
  expect(task).toContain('"source"');expect(task).toContain('"dest"');expect(task.endsWith('\nReview')).toBe(true);
});
it('extracts a call summary and de-duplicates follow-ups',()=>{
  const c=highlights([{who:'me',text:'How do I test?',id:'t'},{who:'bot',text:'It works. Check logs. Check logs.',id:'b'}]);
  expect(c.outcome).toBe('It works.');expect(c.actions).toEqual(['Check logs.']);
});
it('measures pixel changes above noise and marks accepted regions separately',()=>{
  const a=new Uint8ClampedArray(8);
  expect(changed(a,new Uint8ClampedArray([1,2,3,4,25,0,0,0]))).toBe(50);
  expect(()=>changed(a,new Uint8ClampedArray(4))).toThrow();
  expect(feedback([{approved:true,note:'OK',x:18,y:50}])).toContain('Approved at 18%');
});

import {Bots} from '../src/lib/bots/bots.svelte';
import type {App} from '../src/lib/state/app.svelte';
import type {Bot} from '../src/lib/protocol/types';
it('does not replay an uncertain bot request or a concurrent send',async()=>{
  let attempts=0;
  const app={status:'open',warn:()=>{},engine:{listen:()=>()=>{},onStatus:()=>()=>{},
    call:async()=>{attempts++;throw Error('Lost reply')}}} as unknown as App;
  const bots=new Bots(app);
  bots.list=[{id:'lumi',threadId:'chat'} as Bot];
  await Promise.all([bots.send('lumi','do this'),bots.send('lumi','do this')]);
  expect(bots.uncertain.has('lumi')).toBe(true);
  expect(await bots.send('lumi','do this')).toBe(false);
  expect(attempts).toBe(1);
});

it('requires three identical failed steps to flag a loop',()=>{
  const attempt={kind:'run' as const,state:'failed' as const,id:'a',startedAt:now,command:'npm test'};
  expect(repeatedFailure([attempt,attempt,attempt])).toBe(true);
  expect(repeatedFailure([attempt,attempt,{...attempt,state:'ok'}])).toBe(false);
  expect(repeatedFailure([attempt,attempt,{...attempt,command:'npm run build'}])).toBe(false);
});
