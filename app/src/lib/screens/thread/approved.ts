import type {Entry, AgentEntry, Step} from '../../protocol/types';
import type {ReqRec} from './records.svelte';

export type ApprovalGroup = { records: ReqRec[]; steps: Map<Step, ReqRec> };

/** Answer records have a request id but no step id. Keep them with their turn.
 * Only mark an individual step when it has a unique match. */
export function approvalGroups(entries: readonly Entry[], answers: readonly ReqRec[], waiting: Set<string>) {
  const groups = new Map<string,ApprovalGroup>();
  const separate: ReqRec[] = [];
  for (const r of answers) {
    const p = r.pd;
    if (r.no || waiting.has(p.id)) { separate.push(r); continue; }
    let owner: AgentEntry | undefined;
    for (let i = entries.length - 1; i >= 0; --i) {
      const e = entries[i];
      if (e.at > p.at) continue;
      if (e.type === 'user') break;
      if (e.type === 'agent') { owner = e; break; }
    }
    if (!owner) { separate.push(r); continue; }
    const group = groups.get(owner.id) ?? {records: [] as ReqRec[], steps: new Map<Step,ReqRec>()};
    group.records.push(r);
    const candidates = owner.steps.filter(s => !s.parent && (
      p.command ? s.command === p.command && (!p.cwd || !s.cwd || p.cwd === s.cwd)
        : p.path && s.path === p.path && s.kind === p.tool
    ));
    const exact = candidates.filter(s => s.id === p.id);
    const match = exact.length === 1 ? exact[0] : candidates.length === 1 ? candidates[0] : null;
    if (match && !group.steps.has(match)) group.steps.set(match,r);
    groups.set(owner.id,group);
  }
  return {groups,separate};
}
