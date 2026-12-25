import { expect, it } from 'vitest';
import { imports, skillGroups } from '../src/lib/tools/gateway';

it('groups copies while preserving provider and path search', () => {
  const a = { id: '1', source: 'Codex', name: 'Review', description: 'Review code', path: '/first' };
  const b = { ...a, id: '2', path: '/second' };
  const c = { ...b, id: '3', source: 'Claude Code' };
  expect(skillGroups([a,b,c], '')).toEqual([[a,b],[c]]);
  expect(skillGroups([a,b,c], 'codex second')).toEqual([[b]]);
});

it('keeps same-named servers with different commands separate', () => {
  const a = { source: 'Codex', server: { name: 'Test', command: 'first', transport: 'stdio' as const }, omitted: false };
  const b = { ...a, server: { ...a.server, command: 'second' } };
  expect(imports([a,structuredClone(a),b])).toEqual([a,b]);
});
