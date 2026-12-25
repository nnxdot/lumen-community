import { it, expect } from 'vitest';
import { decisions, readBrief, writeBrief, handoff, uniqueBotName, jobGate, laterOptions } from '../src/lib/bots/overview';
import type { Bot, BotActivity, ThreadShell } from '../src/lib/protocol/types';
const now = 5_000_000;
const bot = { id:'lumi', on:true, runsHour:0, runsDay:2, caps:{hour:2,day:4} } as Bot;
const s = { id:'a', attention: {kind:'failure',at:now}, title:'Broken' } as ThreadShell;
const row = { id:'e0', botId:bot.id, at:now, what:'told', note:{kind:'failed',threadId:'a',text:'failure'} } as BotActivity;
const cards = (rows: BotActivity[],shell = s) => decisions([bot],rows,new Map([['a',shell]]),now);
it('groups the same live failure within 30 minutes and isolates earlier or unrelated reports', () => {
  const list = cards([row, {...row, at:now-1800000}, {...row, at:now-1800001}, {...row,botId:'other'},
    {...row, note:{...row.note!,text:'another failure'}}, {...row,what:'saw'}]);
  expect(list).toHaveLength(1);
  expect(list[0].count).toBe(2);
  expect(list[0].evidence).toBe('failure');
});
it('omits resolved, stale, archived and snoozed events', () => {
  for (const x of [{archived:true},{done:true},{snoozedUntil:now+10000},{attention:{...s.attention,kind:'working' as const}}])
    expect(cards([row],{...s,...x})).toEqual([]);
  expect(cards([{...row,at:now-5000}])).toEqual([]);
});
it('keeps credentials out of the decision payload displayed as a title or evidence', () => {
  const [card] = decisions([{...bot,secret:{id:'ask',name:'SENSITIVE',purpose:'private'}}],[],new Map(),now);
  expect(card.title).not.toMatch(/SENSITIVE|private/);
  expect(card.evidence).toBeUndefined();
  expect(card.thread).toBeUndefined();
});
it('retains a free-form brief and round trips pinned notes including deletion', () => {
  const original = 'Review only.\n\n## Lumen pinned notes\nThis was written by hand.';
  expect(readBrief(original)).toEqual({instructions:original,notes:[]});
  const notes = ['Use actual evidence','Review with me'];
  for (const instructions of ['', original]) {
    const b = readBrief(writeBrief(instructions,notes));
    expect(b).toEqual({instructions,notes});
    expect(writeBrief(b.instructions,[])).toBe(instructions);
  }
});
it('does not transfer evidence by default and quotes every line when supplied', () => {
  expect(handoff(' Investigate ')).toBe('Investigate');
  expect(handoff('Investigate','first\nsecond')).toContain('> first\n> second');
});
it('honors both budgets, pause and off', () => {
  expect(jobGate(bot,false)).toBe('');
  expect(jobGate(bot,true)).toMatch(/paused/);
  expect(jobGate({...bot,on:false},false)).toMatch(/off/);
  expect(jobGate({...bot,runsHour:2},false)).toMatch(/Hourly/);
  expect(jobGate({...bot,runsDay:4},false)).toMatch(/Daily/);
});
it('offers available names and future reminder times only', () => {
  expect(uniqueBotName('Lumi',[{name:'lumi '},{name:'Lumi 2'}])).toBe('Lumi 3');
  const t = new Date(2026,11,31,22,0).getTime();
  const opts = laterOptions(t);
  expect(opts.map(o => o.label)).toEqual(['In one hour','Tomorrow morning']);
  expect(opts[1].until).toBe(new Date(2027,0,1,8).getTime());
});
