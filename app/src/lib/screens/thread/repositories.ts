import type { Project, RepoTarget, ThreadShell } from '../../protocol/types';

export type Checkout = RepoTarget & { name: string; branch?: string; worktree?: boolean };

export function localPicker({ desktop, client, guest, bot, enabled, online }: {
  desktop: boolean; client: boolean; guest: boolean; bot: boolean; enabled: boolean; online: boolean;
}) {
  return desktop && !client && !guest && !bot && enabled && online;
}

export function checkouts(s: ThreadShell, projects: Project[], local: string | undefined): Checkout[] {
  if (!local || s.machineId !== local || s.sideOf || s.scheduleId || s.archived) return [];
  const here = projects.filter(p => p.machineId === local && p.isGit);
  const primary = here.find(p => p.id === s.projectId);
  if (!primary) return [];
  const choice = (p: Project): Checkout => ({ projectId: p.id, name: p.name, path: p.path, branch: p.branch });
  return [
    { ...choice(primary), path: s.worktree?.path ?? primary.path, branch: s.worktree?.branch ?? s.branch ?? primary.branch, worktree: !!s.worktree },
    ...here.filter(p => p !== primary).map(choice),
  ];
}

export const targetOf = ({ projectId, path }: Checkout): RepoTarget => ({ projectId, path });
export const keyOf = (c: RepoTarget) => JSON.stringify([c.projectId, c.path]);

export function linkedSend(s: ThreadShell, choices: Checkout[], selected: string[], text: string) {
  if (!['claude', 'codex'].includes(s.agentId) || s.access !== 'acceptEdits' || s.run === 'working' || s.run === 'waiting'
    || s.queued || s.waitingOn || s.attention.pendingId || !text.trim() || !choices.length || selected.length < 1 || selected.length > 4) return;
  const linked = choices.slice(1).filter(c => selected.includes(keyOf(c))).map(targetOf);
  if (linked.length !== selected.length) return;
  return { id: s.id, agentId: s.agentId, model: s.model ?? '', primary: targetOf(choices[0]), linked, text: text.trim() };
}

// Session-only bookmarks. Selecting targets for a message is separate and never persisted.
const links = new WeakMap<object, Map<string, string[]>>();
export function bookmarks(app: object, machine: string, project: string) {
  const key = JSON.stringify([machine, project]);
  let map = links.get(app);
  if (!map) links.set(app, map = new Map());
  return { read: () => map.get(key) ?? [], write: (ids: string[]) => map.set(key, [...ids]) };
}
