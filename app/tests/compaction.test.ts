import { describe, expect, it } from 'vitest';
import type { AgentEntry, NoticeEntry, Step, ThreadShell } from '../src/lib/protocol/types';
import { compactShortcut, idleMs } from '../src/lib/screens/compose/context-controls';
import { contextReceipts } from '../src/lib/screens/thread/parts';
import { drawReply, replyMarks } from '../src/lib/screens/steps/parts';

const agent: AgentEntry = { type:'agent', id:'a', state:'working', text:'📝after', agentId:'claude', steps:[], at:20 };
const note: NoticeEntry = { type:'notice', id:'c', notice:'context', at:21, detail:'Context compacted' };
const plan = {has:false};

describe('compaction receipt placement',()=>{
  it('keeps the boundary where it happened, even with tools at the same text offset',()=>{
    const steps:Step[]=['old','new'].map(id=>({id,kind:'read',textAt:2,startedAt:21,state:'ok'}));
    const receipts=contextReceipts([agent,{...note,relatedEntry:'a',contextAt:[2,1]}]);
    const marks=replyMarks(steps,plan,receipts.byReply.get('a'));
    expect(drawReply(agent.text,marks)?.map(x=>x.key)).toEqual(['t:0','s:old','receipt:c','s:new','t:2']);
    expect(receipts.attached.has('c')).toBe(true);
  });
  it('moves old receipts above the answer, leaving requests and unrelated notices alone',()=>{
    const receipts=contextReceipts([agent,note,{...note,id:'g',detail:'Goal cleared'},{...note,id:'r',detail:'Compaction requested'}]);
    expect([...receipts.attached]).toEqual(['c']);
    expect(drawReply(agent.text,replyMarks([],plan,receipts.byReply.get('a')))?.map(p=>p.k)).toEqual(['receipt','text']);
  });
  it('keeps a separate receipt if the matching turn is on an earlier page',()=>{
    expect(contextReceipts([note]).attached.size).toBe(0);
    expect(contextReceipts([agent,{...note,relatedEntry:'other'}]).attached.size).toBe(0);
  });
});

describe('composer compact shortcut', () => {
  const s = { run:'idle', updatedAt:100, attention:{kind:'none'}, context:{used:85000,size:900000} } as ThreadShell;
  it('tracks the session threshold and the model window as either changes', () => {
    expect(compactShortcut(s,101)).toBe(false);
    expect(compactShortcut({...s,compactWindow:100000},101)).toBe(true);
    expect(compactShortcut({...s,compactWindow:100001},101)).toBe(false);
    expect(compactShortcut({...s,context:{used:85000,size:100000}},101)).toBe(true);
    expect(compactShortcut({...s,context:undefined,compactWindow:50000},101)).toBe(false);
    expect(compactShortcut({...s,context:undefined,run:'working',compacting:true},101)).toBe(true);
  });
  it('keeps the current context for this idle period without hiding warnings', () => {
    expect(compactShortcut(s,100+idleMs,100)).toBe(false);
    expect(compactShortcut({...s,updatedAt:101},101+idleMs,100)).toBe(true);
    expect(compactShortcut({...s,compactWindow:100000},100+idleMs,100)).toBe(true);
  });
  it('offers an idle shortcut only when the thread has settled', () => {
    expect(compactShortcut(s,99+idleMs)).toBe(false);
    expect(compactShortcut(s,100+idleMs)).toBe(true);
    expect(compactShortcut({...s,run:'working'},100+idleMs)).toBe(false);
    expect(compactShortcut({...s,context:undefined},100+idleMs)).toBe(false);
  });
});
