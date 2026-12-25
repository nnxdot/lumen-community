import type { App } from '../../state/app.svelte';
import type { ThreadShell } from '../../protocol/types';

export function contextAgent(s: ThreadShell | undefined, machine: string | undefined, allowed: boolean) {
  if (!allowed || !s || s.machineId !== machine || s.sideOf || s.scheduleId) return;
  const name = s.agentId.split('~')[0];
  if (name === 'codex' || name === 'claude') return name;
  if (s.canCompact) return name;
}

export function threadContext(app: App, s: ThreadShell | undefined) {
  return contextAgent(s, app.info?.machineId, app.has('thread-context') && !app.guest && !app.isBot(s?.agentId));
}

export function contextTitle(spend: boolean) {
  return spend ? 'Context and usage' : 'Thread context';
}

export const idleMs = 3_600_000;

export function compactSize(s: ThreadShell) {
  const size = s.context?.size ?? 0;
  return s.compactWindow && s.compactWindow > 0
    ? Math.min(size, s.compactWindow) : size;
}

// Use the same warning point as the context ring. An active compaction
// remains inspectable until the provider clears it, even if usage resets.
export function compactShortcut(s: ThreadShell, now: number, keptAt?: number) {
  if (s.compacting && s.run === 'working') return true;
  const size = compactSize(s);
  return (!!s.context && size > 0 && s.context.used >= size * 0.85) || (keptAt !== s.updatedAt && idleChoice(s, now));
}

// Providers don't expose a per-thread cache expiry. Offer a choice after a full hour of inactivity.
export function idleChoice(s: ThreadShell, now: number) {
  return !!s.context && s.run === 'idle' && !s.queued && !s.waitingOn
    && !['request', 'question'].includes(s.attention.kind)
    && now - s.updatedAt >= idleMs;
}
