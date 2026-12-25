import { describe, expect, it } from 'vitest';
import type { AgentEntry, NoticeEntry, RequestPending, Step, UserEntry } from '../src/lib/protocol/types';
import { blockTokens, langOf } from '../src/lib/code/highlight';
import { fenceInfo } from '../src/lib/code/fence';
import { approvalScope } from '../src/lib/screens/thread/approval';
import { editCounts } from '../src/lib/screens/thread/changes';
import { contextReceipts } from '../src/lib/screens/thread/parts';
import { dateLabel, isCompaction, markerBefore, priorPrompts, readingHeader } from '../src/lib/screens/thread/timeline';

it('keeps the slim bar stable when its own height changes', () => {
  expect(readingHeader(95, false)).toBe(true);
  expect(readingHeader(83, true)).toBe(true);
  expect(readingHeader(24, true)).toBe(false);
  expect(readingHeader(36, false)).toBe(false);
});

describe('code fence labels', () => {
  it.each<[string, string, string, string | null]>([
    ['ts filename="src/My File.ts"', 'src/My File.ts', 'TypeScript', 'js'],
    ['rust src/inbox.rs', 'src/inbox.rs', 'Rust', 'rust'],
    ['tsx:ui/Header.tsx', 'ui/Header.tsx', 'TSX', 'js'],
    ['python {title="run.py"}', 'run.py', 'Python', 'py'],
    ['C:\\src\\inbox.rs', 'C:\\src\\inbox.rs', 'Rust', 'rust'],
    ['file=src/page.ts', 'src/page.ts', 'TypeScript', 'js'],
    ['js {1,3}', '', 'JavaScript', 'js'],
    ['constructor', '', 'constructor', null],
    ['', '', 'Code', null],
  ])('separates metadata and syntax for %s', (info, file, label, syntax) => {
    const parsed = fenceInfo(info);
    expect(parsed.file).toBe(file);
    expect(parsed.label).toBe(label);
    expect(langOf(parsed.syntax)).toBe(syntax);
  });
  it('preserves the source when highlighting a named block', () => {
    const code = 'const page = 6;\n// next';
    const lines = blockTokens(code, langOf(fenceInfo('ts file=inbox.ts').syntax));
    expect(lines[0][0].k).toBe('kw');
    expect(lines.map(line => line.map(token => token.v).join('')).join('\n')).toBe(code);
  });
});

it('counts only complete edit patches and preserves reported values', () => {
  const step: Step = { id:'s', kind:'edit', state:'ok', startedAt:1, diff:[
    {kind:'hunk', text:'@@'}, {kind:'del', text:'before'}, {kind:'add', text:'after'}, {kind:'context', text:'same'}
  ] };
  expect(editCounts(step)).toEqual({add:1, del:1});
  expect(editCounts({...step, add:0})).toEqual({add:0, del:1});
  expect(editCounts({...step, diffMore:50, add:30})).toEqual({add:30, del:undefined});
});

describe('scope before approval', () => {
  const pd: RequestPending = { type:'request', id:'p', threadId:'t', at:1, tool:'run', command:'cargo test --lib', scopes:['once','project','thread'] };
  it('distinguishes one command from lasting exact and broader grants', () => {
    expect(approvalScope({...pd, always:'cargo test'}, 'once')).toContain('this time only');
    expect(approvalScope(pd, 'thread')).toContain('exact request');
    expect(approvalScope({...pd, always:'cargo test'}, 'project', 'Relay')).toBe('Every thread in Relay · Commands starting with cargo test');
    expect(approvalScope({...pd, tool:'edit', always:'src/ui'}, 'thread')).toContain('Edit files in src/ui');
  });
  it('explains the special Auto lifetime and explicitly restricted app access', () => {
    const computer = { app:'Editor', computer:'Laptop', level:'auto' as const };
    expect(approvalScope({...pd, tool:'computer', computer}, 'once')).toContain('until the thread ends');
    expect(approvalScope({...pd, tool:'computer', computer:{...computer, alwaysAsk:true}}, 'once')).toContain('Only this look');
  });
});

describe('timeline boundaries', () => {
  const at = new Date(2026, 11, 21, 9).valueOf();
  const user: UserEntry = {type:'user', id:'u', at, text:'First request'};
  const agent: AgentEntry = {type:'agent', id:'a', at, agentId:'codex', state:'done', text:'Later output', steps:[]};
  const note: NoticeEntry = {type:'notice', notice:'context', id:'c', at:at + 1, detail:'Context compacted · 1200 tokens before'};
  it('uses local calendar days and ignores the duration of ongoing work', () => {
    const yesterday = new Date(2026, 11, 20, 23, 59).valueOf();
    expect(dateLabel(yesterday, at)).toBe('Yesterday');
    expect(markerBefore({...user, at:yesterday}, user)?.date).toBe(true);
    expect(markerBefore(user, agent)).toBeUndefined();
    const later = {...user, at:at + 3_600_000};
    expect(markerBefore(agent, later)?.session).toBe('Conversation resumed');
    expect(markerBefore({...agent, workedMs:3_500_000}, later)).toBeUndefined();
    expect(markerBefore(user, {...note, notice:'engine-restarted'})?.session).toBe('Engine restarted');
  });
  it('distinguishes requests from completed compactions and stops excerpts at the previous boundary', () => {
    expect(isCompaction({...note, detail:'Compaction requested'})).toBe(false);
    const previous = {...note, id:'previous', at:at - 1};
    const entries = [{...user, id:'old', at:at - 2}, previous, user, agent, note, {...user, id:'later'}];
    expect(priorPrompts(entries, note)).toEqual(['First request']);
    expect(contextReceipts(entries).byReply.get(agent.id)).toEqual([note]);
    expect(priorPrompts([user], note)).toEqual([]);
  });
});
