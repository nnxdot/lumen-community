import {expect,it} from 'vitest';
import type {NoticeEntry} from '../src/lib/protocol/types';
import {groupAlerts, liveWorkingNotice} from '../src/lib/bots/chat-alerts';

const entry = (id:string, threadId='t', text=''):NoticeEntry => ({
  type:'notice', notice:'bot-watch', at:new Date(2026,1,2,9).getTime(), id,
  bot:{botId:'b',threadId,kind:'needs',text},
});

it('shows Working only for the silent live reply, including older chats', () => {
  const note = entry('progress');
  note.bot!.kind = 'working';
  const agent = {id:'current', state:'working' as const, at:note.at - 10000, text:''};
  expect(liveWorkingNotice(note, agent)).toBe(true);
  expect(liveWorkingNotice(note, {...agent, at:note.at + 1})).toBe(false);
  note.bot!.entryId = agent.id;
  expect(liveWorkingNotice(note, agent)).toBe(true);
  expect(liveWorkingNotice(note, {...agent, id:'other'})).toBe(false);
  expect(liveWorkingNotice(note, {...agent, text:'Answer'})).toBe(false);
  for (const state of ['done','failed','stopped'] as const)
    expect(liveWorkingNotice(note, {...agent, state})).toBe(false);
  expect(liveWorkingNotice(note)).toBe(false);
});

it('keeps the search targets and history of adjacent repeats',()=>{
  const {items,runs,parent}=groupAlerts([entry('1'),entry('2'),entry('3'),entry('4','other'),entry('5')]);
  expect(items.map(x=>x.id)).toEqual(['1','4','5']);
  expect(runs.get('1')?.map(x=>x.id)).toEqual(['1','2','3']);
  expect(parent.get('3')).toBe('1');
});
it('preserves different details, states, days, and messages',()=>{
  const alert=entry('1'), other=entry('3');
  const list=[alert,entry('2','t','changed'),other,{...entry('4'),at:alert.at+86400000},
    {...entry('5'),bot:{...alert.bot!,kind:'failed' as const}},entry('6'),
    {...entry('7'),bot:{...alert.bot!,kind:'asked' as const}},entry('8')];
  expect(groupAlerts(list).items).toEqual(list);
});
