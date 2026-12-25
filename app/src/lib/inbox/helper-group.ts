import type { ThreadShell } from '../protocol/types';

const order = ['waiting', 'working', 'failure', 'finished', 'stopped'] as const;
type Status = typeof order[number];
type Helper = Pick<ThreadShell, 'attention' | 'run'>;

function status(k: Helper): Status {
  if (k.run === 'waiting' || k.attention.kind === 'request' || k.attention.kind === 'question') return 'waiting';
  if (k.run === 'working') return 'working';
  if (k.run === 'failed' || k.attention.kind === 'failure') return 'failure';
  if (k.attention.kind === 'working') return 'working';
  return k.attention.kind === 'stopped' ? 'stopped' : 'finished';
}

// Preserve creation order within each state so streaming updates don't shuffle the rows.
export function helperGroup<T extends Helper>(helpers: readonly T[]) {
  const buckets: Record<Status, T[]> = { waiting: [], working: [], failure: [], finished: [], stopped: [] };
  for (const helper of helpers) buckets[status(helper)].push(helper);
  const all = order.flatMap(kind => buckets[kind].map(helper => ({ helper, kind })));
  const visible = all.slice(0, Math.min(3, buckets.waiting.length + buckets.working.length));
  // Waiting helpers already lead the list. Show their total if any are hidden.
  const counts = order
    .filter(kind => buckets[kind].length && (kind !== 'waiting' || buckets.waiting.length > visible.length))
    .map(kind => ({ kind, count: buckets[kind].length }));
  return { all, visible, counts };
}
