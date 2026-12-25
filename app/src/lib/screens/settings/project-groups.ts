import type { Machine, Project, ThreadShell } from '../../protocol/types';

export type ProjectSort = 'custom' | 'recent' | 'name' | 'count';

export function projectActivity(ids: string[], shells: ReadonlyMap<string, ThreadShell>) {
  const stats = new Map<string, { count: number; latest: number; working: number }>();
  for (const id of ids) {
    const t = shells.get(id);
    if (!t?.projectId) continue;
    const s = stats.get(t.projectId) ?? { count: 0, latest: 0, working: 0 };
    s.count++;
    s.latest = Math.max(s.latest, t.updatedAt);
    if (t.run === 'working' && !t.archived) s.working++;
    stats.set(t.projectId, s);
  }
  return stats;
}

// Preserve projects even if the device list hasn't caught up with the project events yet.
export function projectDevices(machines: Machine[], projects: Project[]) {
  const byId = new Map<string, Machine | undefined>(machines.map(m => [m.id, m]));
  for (const p of projects) if (!byId.has(p.machineId)) byId.set(p.machineId, undefined);
  return [...byId].map(([id, machine]) => ({ id, machine }));
}

export function projectGroups(projects: Project[], query: string, sort: ProjectSort, stats: ReturnType<typeof projectActivity>) {
  const groups = new Map<string, Project[]>();
  const q = query.trim().toLowerCase();
  for (const p of projects) {
    if (q && ![p.name, p.path, p.branch].some(value => value?.toLowerCase().includes(q))) continue;
    const rows = groups.get(p.machineId) ?? [];
    rows.push(p);
    groups.set(p.machineId, rows);
  }
  for (const rows of groups.values()) {
    if (sort === 'name') rows.sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }));
    else if (sort !== 'custom') {
      const key = sort === 'count' ? 'count' : 'latest';
      rows.sort((a, b) => (stats.get(b.id)?.[key] ?? 0) - (stats.get(a.id)?.[key] ?? 0));
    }
  }
  return groups;
}
