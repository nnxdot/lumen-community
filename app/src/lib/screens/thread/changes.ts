import type { Step } from '../../protocol/types';

// Older steps can hold a complete patch without totals. Never count a partial
// patch as the whole change or override the agent's reported zero.
export function editCounts(step: Step) {
  let { add, del } = step;
  if ((step.kind === 'edit' || step.kind === 'write') && step.diff?.length && !step.diffMore) {
    add ??= step.diff.filter(line => line.kind === 'add').length;
    del ??= step.diff.filter(line => line.kind === 'del').length;
  }
  return { add, del };
}
