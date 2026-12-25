import { tidyId } from '../src/lib/model-name';
import { expect, it } from 'vitest';
import { choices, program, programs, switchModel } from '../src/lib/daybreak';
import type { Agent } from '../src/lib/protocol/types';
import { pressModel, samePick } from '../src/lib/screens/compose/pick';
const agent = (ids: string[], id = 'codex') => ({
  id, name: 'Codex', installed: true, defaultModel:'a',
  models: ids.map(id => ({ id, name:id, efforts:['low'] })),
} as Agent);
const names = ['a', 'b', 'daybreakBlue:b', 'daybreakBlue:a', 'daybreakRed:c', 'daybreakRed:b'];
it('scopes the toggle to the selected signed-in Codex instance', () => {
  expect(programs(agent(['a']))).toEqual([]);
  expect(programs(agent(names, 'codex~work'))).toEqual(['Blue','Red']);
  expect(programs(agent(names, 'opencode'))).toEqual([]);
  expect(programs({...agent(names), problem:'not-signed-in'} as Agent)).toEqual([]);
  expect(programs(agent(['a', 'daybreakRed:b']))).toEqual(['Red']);
});
it('includes all compatible models without mixing programs or retired aliases', () => {
  const a = agent([...names, 'gpt-daybreak-red-latest']);
  expect(choices(a).map(m=>m.id)).toEqual(['a','b']);
  expect(choices(a,'Blue').map(m=>m.id)).toEqual(names.slice(2,4));
  expect(choices(a,'Red').map(m=>m.id)).toEqual(names.slice(4));
  expect(choices(agent(['a']),'Blue')).toEqual([]);
});
it('retains the same supported model and effort when switching programs', () => {
  const a=agent(names);
  expect(switchModel(a,'b','Blue')).toBe('daybreakBlue:b');
  expect(switchModel(a,'daybreakBlue:b','Red')).toBe('daybreakRed:b');
  expect(switchModel(a,'daybreakRed:c')).toBe('a');
  expect(switchModel(a,'daybreakBlue:b')).toBe('b');
  expect(switchModel(agent(['a']),'a','Blue')).toBeUndefined();
  const old={agentId:'codex',model:'b',effort:'low'};
  const next=pressModel(a,old,'daybreakBlue:b');
  expect(samePick(old,next,a)).toBe(false);
  expect(next.effort).toEqual('low');
  expect(program(next.model)).toEqual('Blue');
});

it('keeps an old reply legible after account access changes', () => {
  expect(tidyId('daybreakBlue:gpt-6-sol')).toBe(tidyId('gpt-6-sol') + ' · Daybreak Blue');
});
