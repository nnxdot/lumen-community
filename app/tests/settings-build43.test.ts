import { describe, expect, it } from 'vitest';
import type { App } from '../src/lib/state/app.svelte';
import { settingsGroups, shownPane } from '../src/lib/screens/settings/settings-groups';
import { settingsHits } from '../src/lib/screens/settings/settings-search';
import { FIND } from '../src/lib/words-settings';

const panes = (has = (_feature: string) => true, guest = false) =>
  settingsGroups(has, false, guest).flatMap(group => group.panes);

function search(q: string, missing: string[] = [], guest = false) {
  const has = (feature: string) => !missing.includes(feature);
  const app = {
    has, guest, agents: [{ installed: true, name: 'Test' }],
    projects: ['one', 'two', 'offline'].map(id => ({ id, machineId: id, path: '/' + id, name: 'Desk' })),
    machine: (name: string) => ({ name, online: name !== 'offline' }),
  } as unknown as App;
  return settingsHits(app, q, panes(has, guest), 4) ?? [];
}

describe('Build 43 Settings', () => {
  it('keeps existing keys while separating preferences on all devices', () => {
    for (const tab of ['threads', 'conversations', 'voice', 'account', 'profile'] as const)
      expect(shownPane(tab, panes())).toBe(tab);
    expect(shownPane('general', panes())).toBe('threads');
    expect(shownPane('memory', panes())).toBe('projects');
    expect(FIND.threads.every(([, , place]) => place === 'Inbox & review')).toBe(true);
    expect(panes(f => f !== 'account')).not.toContain('profile');
    expect(panes(f => f !== 'profiles')).not.toContain('profile');
    expect(panes(undefined, true)).not.toContain('profile');
  });

  it.each([
    ['default model', 'conversations', 'Model'],
    ['ollama', 'conversations', 'Utility model'],
    ['typing', 'conversations', 'Composer'],
    ['voice dictionary', 'voice', 'Dictionary'],
    ['whisper', 'voice', 'On-device speech'],
    ['inbox archive', 'threads', 'Archive done threads'],
    ['profile avatar', 'profile', 'Edit profile'],
    ['heatmap', 'profile', 'Token activity'],
    ['publish link', 'profile', 'Share profile'],
    ['compare plans', 'account', 'Plans'],
    ['release channel', 'about', 'Updates on this device'],
  ])('opens the correct section for %s', (query, section, label) => {
    expect(search(query)[0]).toMatchObject({ section, label });
  });

  it('does not suggest unavailable controls', () => {
    expect(search('dictionary', ['dictionary'])).toEqual([]);
    expect(search('ollama', ['utility-models'])).toEqual([]);
    expect(search('ollama', [], true)).toEqual([]);
    expect(search('avatar', [], true)).toEqual([]);
  });

  it('offers direct memory links for online projects even with identical names', () => {
    expect(search('project memory').map(hit => hit.memoryId)).toEqual(['one', 'two']);
    expect(search('notes two')[0]).toMatchObject({ section: 'projects', memoryId: 'two' });
    expect(search('memory', ['memory'])).toEqual([]);
    expect(search('projects').some(hit => hit.memoryId)).toBe(false);
  });
});
