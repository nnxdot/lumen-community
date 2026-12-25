import type { Entry, ThreadShell } from '../protocol/types';

export function latest(entries: Entry[]) {
  const e = entries.findLast(e => e.type !== 'notice');
  return e?.type === 'agent' ? e : undefined;
}

export function diagnose(s: ThreadShell, entries: Entry[], online: boolean) {
  const last = latest(entries);
  if (!online) return ['Disconnected', 'Reconnect and refresh before repeating a request. Work may still be running.'];
  if (s.run === 'waiting' || ['question','request'].includes(s.attention.kind))
    return ['Waiting for you', 'Answer the open question or review the approval in this thread.'];
  if (s.run === 'failed') {
    const reason = last?.failureKind;
    return [reason === 'limit' ? 'Usage limit reached' : reason === 'signed-out' ? 'Sign in to the agent' :
      reason === 'not-installed' ? 'Agent missing' : reason === 'offline' ? 'Provider offline' : 'Run failed',
      last?.failure?.message || s.attention.detail || 'Review the last steps before trying again.'];
  }
  if (s.run === 'working') {
    if (s.waitingOn) return ['Waiting on helpers', 'Check the active helpers for progress.'];
    if (s.agentWait?.attempt) return ['Provider retrying', s.agentWait.message || 'The agent is handling this retry.'];
    if (s.quietSince || s.agentWait) return ['No recent output', 'The process may still be running. Refresh before stopping it.'];
    return ['Working', s.attention.detail || 'The engine reports an active run.'];
  }
  if (s.attention.kind === 'stopped' || last?.state === 'stopped') return ['Stopped', 'Check for partial changes before continuing.'];
  if (s.queued) return ['Queued', 'Check the queue and any scheduled delivery time.'];
  return ['Idle', last?.state === 'done' ? 'The last reply ended. Check the result before marking it done.' : 'No active run reported.'];
}

export function brief(entries: Entry[]) {
  return entries.filter(e => e.type !== 'notice').slice(-12).map(e => ({
    role: e.type === 'user' ? 'You' : e.agentId,
    text: e.text.length > 1200 ? e.text.slice(0,1200) + '…' : e.text,
    files: e.type === 'user' ? e.attachments?.map(a => a.name) : undefined
  }));
}

export function canSwitch(s: ThreadShell) {
  return !s.done && !s.archived && !s.queued && !s.compacting && !s.sideOf &&
    (s.run === 'idle' || s.run === 'failed') && !['request','question'].includes(s.attention.kind);
}

export function quotaSwitch(s: ThreadShell, entries: Entry[], from: string, prior?: string) {
  const a = latest(entries);
  return canSwitch(s) && s.run === 'failed' && s.agentId === from && a?.agentId === from &&
    a.id !== prior && a.state === 'failed' && a.failureKind === 'limit';
}
