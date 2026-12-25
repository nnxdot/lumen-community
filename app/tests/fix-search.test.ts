// Round 9, lane fix: the search's `is:archived` and `#tag` (what lanes inbox and newthread left between them), as the
// current Lumen's ListFilters.kt and searchThreads have them.
import { describe, expect, it } from 'vitest';
import { matchesAll, parse, takeTags, taking, type World } from '../src/lib/newthread/filters';
import type { ThreadShell } from '../src/lib/protocol/types';

const world: World = { agentNames: (id) => [id], projectName: () => 'lumen', machineName: () => 'Mac mini', projects: ['lumen'], machines: ['Mac mini'] };
const shell = (o: Partial<ThreadShell>): ThreadShell =>
  ({ id: 't', title: 'x', agentId: 'claude', machineId: 'm1', projectId: 'p1', run: 'idle', unread: false, done: false, attention: { kind: 'none', at: 0 }, ...o }) as ThreadShell;
const f = (t: string) => parse(t).filters;

describe('is:archived', () => {
  it('finds archived threads only, and a filtered search leaves them out unless it asks', () => {
    expect(f('is:archived')).toMatchObject([{ key: 'is', value: 'archived' }]);
    expect(f('is:arch')[0].value).toBe('archived');
    expect(matchesAll(f('is:archived'), shell({ archived: true }), world)).toBe(true);
    expect(matchesAll(f('is:archived'), shell({}), world)).toBe(false);
    expect(matchesAll(f('agent:claude'), shell({ archived: true }), world)).toBe(false);
    expect(matchesAll(f('agent:claude is:archived'), shell({ archived: true }), world)).toBe(true);
    // An archived thread is in no other state, and a search with no filter is untouched.
    expect(matchesAll(f('is:archived is:unread'), shell({ archived: true, unread: true }), world)).toBe(false);
    expect(matchesAll([], shell({ archived: true }), world)).toBe(true);
  });
});

describe('#tag', () => {
  it('narrows to the threads with that tag, written as the app keeps tags', () => {
    expect(parse('login #Bug').filters).toMatchObject([{ key: 'tag', value: 'bug' }]);
    expect(parse('login #Bug').words).toBe('login');
    expect(matchesAll(f('#bug'), shell({ tags: ['bug', 'release'] }), world)).toBe(true);
    expect(matchesAll(f('#bug #release'), shell({ tags: ['bug'] }), world)).toBe(false);
    expect(matchesAll(f('#bug'), shell({ tags: ['bug'], archived: true }), world)).toBe(false);
    // A lone # is words, or being typed when it is the last word.
    expect(parse('c # d').words).toBe('c # d');
    expect(parse('fix #').completing).toEqual({ key: 'tag', value: '' });
    expect(parse('fix #rel').completing).toEqual({ key: 'tag', value: 'rel' });
  });
  it('becomes a chip when finished and is taken from a hint as #name', () => {
    expect(takeTags('#bug ')).toEqual({ rest: '', tags: ['#bug'] });
    expect(taking(parse('fix #re'), 'tag', 'release')).toBe('fix #release ');
    expect(taking(parse('fix'), 'tag')).toBe('fix #');
    expect(parse(['#bug', 'is:done', 'x'].join(' ')).filters.map((x) => x.key)).toEqual(['tag', 'is']);
  });
});
