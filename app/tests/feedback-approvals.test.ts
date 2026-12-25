import { describe, expect, it } from 'vitest';
import type { AgentEntry, Step } from '../src/lib/protocol/types';
import { approvalGroups } from '../src/lib/screens/thread/approved';
import type { ReqRec } from '../src/lib/screens/thread/records.svelte';
const step = (id:string) => ({ id, command:'npm test', kind:'run' } as Step);
const reply = (id:string,at:number,steps:Step[]) => ({type:'agent',id,at,steps} as AgentEntry);
const request = (id:string,at:number) => ({pd:{id,at,command:'npm test'},no:false,text:'Approved'} as ReqRec);

describe('inline approvals',()=>{
  it('keeps repeated commands in their own turns and avoids guessing between identical steps',()=>{
    const entries=[reply('one',1,[step('a')]),reply('two',5,[step('b'),step('c')])];
    const {groups,separate}=approvalGroups(entries,[request('first',2),request('second',6)],new Set());
    expect(groups.get('one')?.steps.get(entries[0].steps[0])?.pd.id).toBe('first');
    expect(groups.get('two')?.steps.size).toBe(0);
    expect(groups.get('two')?.records[0].pd.id).toBe('second');
    expect(separate).toEqual([]);
  });
  it('keeps denials, offline decisions and records without a loaded turn visible',()=>{
    const rows=[request('old',1), { ...request('no',4), no:true },request('pending',5)];
    expect(approvalGroups([reply('one',2,[step('a')])],rows,new Set(['pending'])).separate).toEqual(rows);
  });
});
