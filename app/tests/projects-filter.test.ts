// Round 15, lane desk (item 5): several projects in the list's filter (state/projects-filter.ts).
import { describe, expect, it } from 'vitest';
import { chosenProjects, projectsFilter, toggled, without } from '../src/lib/state/projects-filter';

describe('several projects in the filter', () => {
  it('reads none, one or several', () => {
    expect(chosenProjects(null)).toEqual([]);
    expect(chosenProjects({ machineId: 'm' })).toEqual([]);
    expect(chosenProjects({ tag: 't' })).toEqual([]);
    expect(chosenProjects({ projectId: 'a' })).toEqual(['a']);
    expect(chosenProjects({ projects: ['a', 'b'] })).toEqual(['a', 'b']);
  });
  it('keeps one project as { projectId } and several as { projects }, each once', () => {
    expect(projectsFilter([])).toBeNull();
    expect(projectsFilter(['a'])).toEqual({ projectId: 'a' });
    expect(projectsFilter(['a', 'b', 'a'])).toEqual({ projects: ['a', 'b'] });
  });
  it('adds and takes out one', () => {
    expect(toggled(null, 'a')).toEqual({ projectId: 'a' });
    expect(toggled({ projectId: 'a' }, 'b')).toEqual({ projects: ['a', 'b'] });
    expect(toggled({ projects: ['a', 'b'] }, 'a')).toEqual({ projectId: 'b' });
    expect(toggled({ projectId: 'a' }, 'a')).toBeNull();
    // A machine or a tag chosen gives way to the project.
    expect(toggled({ machineId: 'm' }, 'a')).toEqual({ projectId: 'a' });
  });
  it('drops a project that is gone, and leaves a filter without it alone', () => {
    expect(without({ projects: ['a', 'b', 'c'] }, 'b')).toEqual({ projects: ['a', 'c'] });
    expect(without({ projects: ['a', 'b'] }, 'b')).toEqual({ projectId: 'a' });
    expect(without({ projectId: 'a' }, 'a')).toBeNull();
    expect(without({ projectId: 'a' }, 'b')).toBeUndefined();
    expect(without({ machineId: 'm' }, 'a')).toBeUndefined();
  });
});
