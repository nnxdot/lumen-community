// Round 23 settings, lane rest: the pieces of Projects (polish 19), Keys (20), Import (21) and About (22) that are
// plain logic, checked without a screen.
import { describe, expect, it } from 'vitest';
import { lastTwoWeeks, sparkPoints, workingIn } from '../src/lib/screens/settings/projects-r23s';
import { findKeys, keyGroups } from '../src/lib/screens/settings/keys-r23s';
import { buildLines } from '../src/lib/screens/settings/about-r23s';
import { importSummary } from '../src/lib/import/import-r23s';
import { projectActivity, projectDevices, projectGroups } from '../src/lib/screens/settings/project-groups';
import type { Project, ThreadShell } from '../src/lib/protocol/types';
import type { ImportSource } from '../src/lib/protocol/types-import';

const DAY = 86_400_000;
const noon = new Date(2026, 11, 5, 12).getTime();
const shell = (o: Partial<ThreadShell>): ThreadShell => ({ id: 't', machineId: 'm', title: '', agentId: 'claude', access: 'plan', createdAt: noon, updatedAt: noon, run: 'idle', attention: { kind: 'none' }, unread: false, done: false, queued: 0, ...o }) as ThreadShell;

describe('projects (polish 19)', () => {
  it('sorts on activity and thread count within each device without changing the saved order', () => {
    const projects = ['a', 'b', 'c'].map((id, order): Project => ({
      id, name: 'same', path: '/test/' + id, order, machineId: id === 'b' ? 'pc' : 'mac', color: '#ffffff', isGit: false, working: 0,
    }));
    const stats = projectActivity(['1','2','3'], new Map([
      ['1', shell({ projectId: 'a', updatedAt: 100 })],
      ['2', shell({ projectId: 'c', updatedAt: 150 })],
      ['3', shell({ projectId: 'a', updatedAt: 120 })],
    ]));
    const order = (sort: 'recent' | 'count' | 'custom') => projectGroups(projects, ' Same ', sort, stats).get('mac')?.map(p => p.id);
    expect(order('recent')).toEqual(['c', 'a']);
    expect(order('count')).toEqual(['a', 'c']);
    expect(order('custom')).toEqual(['a', 'c']);
    expect(projects.map(p => p.id)).toEqual(['a', 'b', 'c']);
    expect(projectDevices([], projects).map(d => d.id)).toEqual(['mac', 'pc']);
  });
  it('counts the threads working now in a project, not those waiting or archived', () => {
    const ss = [shell({ projectId: 'a', run: 'working' }), shell({ projectId: 'a', run: 'waiting' }), shell({ projectId: 'a', run: 'working', archived: true }), shell({ projectId: 'b', run: 'working' })];
    expect(workingIn('a', ss)).toBe(1);
  });
  it('draws its last two weeks, a thread once a day, older ones left out', () => {
    const ss = [
      shell({ projectId: 'a', createdAt: noon, updatedAt: noon + 1000 }),
      shell({ projectId: 'a', createdAt: noon - 3 * DAY, updatedAt: noon }),
      shell({ projectId: 'a', createdAt: noon - 40 * DAY, updatedAt: noon - 30 * DAY }),
      shell({ projectId: 'b', createdAt: noon, updatedAt: noon }),
    ];
    const d = lastTwoWeeks('a', ss, noon);
    expect(d).toHaveLength(14);
    expect(d[13]).toBe(2);
    expect(d[10]).toBe(1);
    expect(d.reduce((x, y) => x + y, 0)).toBe(3);
  });
  it('keeps the line inside its box, flat at the bottom when there was nothing', () => {
    expect(sparkPoints([0, 0, 0], 80, 24)).toBe('0,22 40,22 80,22');
    const p = sparkPoints([0, 4, 2], 80, 24).split(' ').map((x) => x.split(',').map(Number));
    expect(p[1]).toEqual([40, 2]);
    expect(p.every(([x, y]) => x >= 0 && x <= 80 && y >= 0 && y <= 24)).toBe(true);
  });
});

describe('keys (polish 20)', () => {
  it('names the modifier as the computer does', () => {
    const mac = keyGroups('mac').flatMap((g) => g.rows).find((r) => r.what === 'New thread');
    const pc = keyGroups('windows').flatMap((g) => g.rows).find((r) => r.what === 'New thread');
    expect(mac?.alts[0]).toEqual(['⌘', 'N']);
    expect(pc?.alts[0]).toEqual(['Ctrl', 'N']);
  });
  it('says @ names models and projects too', () => {
    expect(keyGroups('mac').flatMap((g) => g.rows).some((r) => r.alts[0][0] === '@' && /model/.test(r.what))).toBe(true);
  });
  it('finds a key by its action or its cap, and keeps the groups that hold one', () => {
    const g = keyGroups('mac');
    expect(findKeys(g, '').length).toBe(g.length);
    const deny = findKeys(g, 'deny');
    expect(deny.flatMap((x) => x.rows).some((r) => r.what === 'Deny')).toBe(true);
    expect(findKeys(g, '⌘k').flatMap((x) => x.rows).some((r) => r.what.startsWith('Search'))).toBe(true);
    expect(findKeys(g, 'ctrl k').flatMap((x) => x.rows).some((r) => r.what.startsWith('Search'))).toBe(true);
    expect(findKeys(g, 'zzzz')).toEqual([]);
  });
});

describe('import (polish 21)', () => {
  const src = (o: Partial<ImportSource>): ImportSource => ({ app: 'claude', place: '', threads: 10, imported: 0, peek: [], ...o });
  it('says how many are new since the last import, never, all, or up to date', () => {
    expect(importSummary(src({ threads: 212, imported: 180, lastAt: noon - DAY }), noon).fresh).toBe(32);
    expect(importSummary(src({ imported: 0 }), noon).state).toBe('never');
    expect(importSummary(src({ imported: 10, lastAt: noon }), noon).state).toBe('done');
    expect(importSummary(src({ imported: 4, lastAt: noon }), noon).state).toBe('new');
  });
});

describe('about (polish 22)', () => {
  it("takes three lines from the update's notes, else What's New's own list", () => {
    expect(buildLines('- One\n* Two\n\nThree\nFour', ['a', 'b', 'c', 'd'])).toEqual(['One', 'Two', 'Three']);
    expect(buildLines('', ['a', 'b', 'c', 'd'])).toEqual(['a', 'b', 'c']);
    expect(buildLines(undefined, ['a'])).toEqual(['a']);
  });
});
