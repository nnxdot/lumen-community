// Round 9, lane newthread: search filters (SHELL-03), marks in a found line, "@" thread mentions (THREAD-09) and find
// in a thread (THREAD-18), as plain functions.
import { describe, expect, it } from 'vitest';
import { matches, matchesAll, parse, takeTags, taking, without, hintValues, type World } from '../src/lib/newthread/filters';
import { marked } from '../src/lib/newthread/mark';
import { linkMentions, mentionPut, parts, unlinkMentions } from '../src/lib/newthread/mention-threads';
import { matching } from '../src/lib/newthread/find.svelte';
import type { Entry, ThreadShell } from '../src/lib/protocol/types';

const world: World = {
  agentNames: (id) => ({ claude: ['claude', 'Claude Code'], codex: ['codex', 'Codex'] })[id] ?? [id],
  projectName: (id) => ({ p1: 'lumen', p2: 'lumen-site', p3: 'my app' })[id ?? ''],
  machineName: (id) => ({ m1: 'Mac mini', m2: 'build-box' })[id],
  projects: ['lumen', 'lumen-site', 'my app'],
  machines: ['Mac mini', 'build-box'],
};
const shell = (o: Partial<ThreadShell>): ThreadShell =>
  ({ id: 't', title: 'x', agentId: 'claude', machineId: 'm1', projectId: 'p1', run: 'idle', unread: false, done: false, attention: { kind: 'none', at: 0 }, ...o }) as ThreadShell;

describe('search filters', () => {
  it('takes a search apart into filters and words', () => {
    const q = parse('fix the agent:codex is:fai project:"my app" foo:bar is:bogus tests');
    expect(q.words).toBe('fix the foo:bar is:bogus tests');
    expect(q.filters.map((f) => [f.key, f.value])).toEqual([
      ['agent', 'codex'],
      ['is', 'failed'],
      ['project', 'my app'],
    ]);
    expect(q.completing).toBeNull();
    expect(parse('test is:').completing).toEqual({ key: 'is', value: '' });
    expect(parse('test is:').filters).toEqual([]);
    expect(parse('AGENT:cl').completing).toEqual({ key: 'agent', value: 'cl' });
    // "is:d" spells done alone; "is:" with a beginning two words share is words.
    expect(parse('is:d').filters[0].value).toBe('done');
    expect(parse('is:needs_you').filters[0].value).toBe('needs-you');
  });
  it('removes and adds filters as typed', () => {
    const q = parse('fix agent:codex now');
    expect(without(q, q.filters[0])).toBe('fix now');
    expect(taking(parse('fix'), 'is')).toBe('fix is:');
    expect(taking(parse('fix is:fa'), 'is', 'failed')).toBe('fix is:failed ');
    expect(taking(parse('fix project:my'), 'project', 'my app')).toBe('fix project:"my app" ');
  });
  it('a finished filter becomes a chip', () => {
    expect(takeTags('is:failed ')).toEqual({ rest: '', tags: ['is:failed'] });
    expect(takeTags('fix agent:codex the')).toEqual({ rest: 'fix the', tags: ['agent:codex'] });
    expect(takeTags('fix is:fai')).toBeNull();
    expect(takeTags('fix is:bogus ')).toBeNull();
  });
  it('matches threads as the current Lumen does', () => {
    const f = (t: string) => parse(t).filters;
    expect(matchesAll(f('agent:claude'), shell({}), world)).toBe(true);
    expect(matchesAll(f('agent:claudecode'), shell({}), world)).toBe(true);
    expect(matchesAll(f('agent:codex'), shell({}), world)).toBe(false);
    // A project called exactly that is that one only; otherwise any that holds it.
    expect(matches(f('project:lumen')[0], shell({ projectId: 'p2' }), world)).toBe(false);
    expect(matches(f('project:site')[0], shell({ projectId: 'p2' }), world)).toBe(true);
    expect(matches(f('on:box')[0], shell({ machineId: 'm2' }), world)).toBe(true);
    expect(matches(f('is:failed')[0], shell({ attention: { kind: 'failure', at: 0 } as ThreadShell['attention'] }), world)).toBe(true);
    expect(matches(f('is:unread')[0], shell({ unread: true }), world)).toBe(true);
    expect(matches(f('is:working')[0], shell({ run: 'waiting' }), world)).toBe(true);
    expect(matches(f('is:done')[0], shell({ done: true }), world)).toBe(true);
    expect(matches(f('has:changes')[0], shell({ change: { files: 2, add: 1, del: 0 } }), world)).toBe(true);
    expect(matches(f('has:pr')[0], shell({}), world)).toBe(false);
    expect(hintValues(['claude', 'codex', 'cursor'], 'c')).toEqual(['claude', 'codex', 'cursor']);
    expect(hintValues(['lumen', 'lumen-site', 'relay'], 'site')).toEqual(['lumen-site']);
  });
});

describe('marks', () => {
  it('marks each word where a word starts', () => {
    expect(marked('Run the tests; RetryTests pass', ['the', 'tests'])).toEqual([
      { t: 'Run ', on: false },
      { t: 'the', on: true },
      { t: ' ', on: false },
      { t: 'tests', on: true },
      { t: '; RetryTests pass', on: false },
    ]);
    expect(marked('nothing', [])).toEqual([{ t: 'nothing', on: false }]);
  });
});

describe('@ a thread', () => {
  it('goes in as words and is sent as its link', () => {
    const put = mentionPut('t-1', { key: 't:t-paged', label: 'Paged [thread] list', kind: 'thread' });
    expect(put).toBe('@Paged thread list ');
    const typed = `Compare with ${put}and @Paged thread list again`;
    const sent = linkMentions('t-1', typed);
    expect(sent).toBe('Compare with @[Paged thread list](lumen:thread/t-paged) and @Paged thread list again');
    expect(unlinkMentions(sent)).toBe(typed);
    expect(linkMentions('t-other', typed)).toBe(typed);
    // Edited away, it stays words.
    expect(linkMentions('t-1', 'Compare with @Paged list')).toBe('Compare with @Paged list');
    expect(parts(sent)).toEqual([{ text: 'Compare with ' }, { text: '@Paged thread list', threadId: 't-paged' }, { text: ' and @Paged thread list again' }]);
    expect(parts('plain')).toEqual([{ text: 'plain' }]);
  });
});

describe('find in a thread', () => {
  it('looks in what was said and in the steps', () => {
    const entries = [
      { type: 'user', id: 'e1', at: 0, text: 'Fix the upload' },
      { type: 'agent', id: 'e2', at: 0, agentId: 'claude', state: 'done', text: 'Done.', steps: [{ id: 's', kind: 'run', state: 'ok', startedAt: 0, command: 'npm test -- upload' }] },
      { type: 'notice', id: 'e3', at: 0, notice: 'stopped' },
      { type: 'agent', id: 'e4', at: 0, agentId: 'claude', state: 'done', text: 'UPLOAD works', steps: [] },
    ] as unknown as Entry[];
    expect(matching(entries, 'upload')).toEqual(['e1', 'e2', 'e4']);
    expect(matching(entries, '  ')).toEqual([]);
  });
});
