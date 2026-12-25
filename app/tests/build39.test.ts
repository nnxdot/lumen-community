import { describe, it, expect } from 'vitest';
import { registryIds } from '../src/lib/ui/registry-icons';
import { updateReceipt } from '../src/lib/fleet/model';
import { inUsage } from '../src/lib/usage';
import type { UpdateState, Usage } from '../src/lib/protocol/types';

describe('Build 39', () => {
  it('recognizes a new usage source by its reported windows and keeps warnings separate', () => {
    const a = { installed:true };
    for (const agentId of ['devin','devin~work','acp:test','unrecognized']) {
      const u: Usage={agentId, readable:false, windows:[]};
      expect(inUsage(u,a)).toBe(false);
      expect(inUsage({...u,readable:true},a)).toBe(false);
      expect(inUsage({...u,readable:true,noLimits:true,windows:[{name:'week',usedPct:98}]},a)).toBe(true);
    }
  });
  it('only resolves registry-owned SVGs indexed under a public id', () => {
    const base='https://cdn.agentclientprotocol.com/registry/v1/latest/';
    expect([...registryIds({agents:[{id:'gemini',icon:base+'gemini.svg'},
      {id:'x',icon:'https://example.org/x.svg'}, {id:'../x',icon:base+'../x.svg'},
      {id:'test',icon:base+'test.svg?user=1'}, null]})]).toEqual(['gemini']);
  });
  it('distinguishes requests, running versions, rollback and genuine update errors', () => {
    const state = {build:38,phase:'idle'} as UpdateState;
    expect(updateReceipt(state,'Requested lumen 39')?.state).toBe('waiting');
    expect(updateReceipt(state,'Requested lumen Build 38')?.state).toBe('confirmed');
    expect(updateReceipt({...state,build:40},'Requested lumen 39')?.text).toBe('Running Build 40');
    expect(updateReceipt({...state,error:'Install failed'},'Requested lumen 39')?.text).toBe('Install failed');
    expect(updateReceipt(state,'Requested codex 39')?.text).toBe('Requested codex 39');
    expect(updateReceipt({...state,wentBack:{from:39,to:38}} as UpdateState,'Requested lumen 39')?.state).toBe('failed');
  });
});
