// New thread's keys remember the last choice for each project (POLISH.md 62): the agent, its model and effort, the
// access level and where it works, kept on this device when a thread is started. Full access is never brought back
// by itself: a project last started at Full access opens at the default level again. Loaded with the composer.
import { agentsOn, newThreadMachine } from './machine-agents.svelte';
import type { App, NewThread } from './app.svelte';
import type { Access } from '../protocol/types';

const KEY = 'lumen.newthread.last';
type Kept = { agentId: string; model?: string; effort?: string; access?: Access; worktree?: boolean };

function read(): Record<string, Kept> {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) || '{}');
    return v && typeof v === 'object' ? v : {};
  } catch {
    return {};
  }
}

/** The project's last choices, put on New thread once per project it is pointed at (a kept draft keeps its own). */
export function recall(app: App) {
  const n = app.newThread;
  if (!n) return;
  const key = n.projectId ?? '';
  if (n.picked === key) return;
  const next: NewThread = { ...n, picked: key };
  const r = read()[key];
  const on = r ? newThreadMachine(app) : undefined;
  const list = on ? agentsOn(app, on) : undefined;
  const a = r && (on ? list?.find(item => item.id === r.agentId) : app.agent(r.agentId));
  if (r && a && a.installed && !a.problem) {
    const own = app.startsWith(a.id, a);
    next.agentId = a.id;
    next.model = r.model && a.models.some((m) => m.id === r.model) ? r.model : own.model;
    next.effort = r.effort && a.efforts?.includes(r.effort) ? r.effort : own.effort;
  }
  if (r?.access && r.access !== 'fullAccess') next.access = r.access;
  if (r && typeof r.worktree === 'boolean' && app.has('worktrees') && app.project(n.projectId)?.isGit) next.worktree = r.worktree;
  app.newThread = next;
}

export function keep(n: NewThread) {
  const all = read();
  all[n.projectId ?? ''] = { agentId: n.agentId, ...(n.model ? { model: n.model } : {}), ...(n.effort ? { effort: n.effort } : {}), access: n.access, ...(n.worktree !== undefined ? { worktree: !!n.worktree } : {}) };
  try {
    localStorage.setItem(KEY, JSON.stringify(all));
  } catch {
    /* a private window: nothing is kept */
  }
}
