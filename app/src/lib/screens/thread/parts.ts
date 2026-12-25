// r16-answer (docs/TURNS.md, "An answer carries the work on"): a reply goes on below her answer, or a message she sent
// into it, as a new agent entry; the part before it carries `goesOn`.
import { isCompaction } from './timeline';
import type * as P from '../../protocol/types';

/** A part that ended at her words before it said or did anything: nothing to draw. */
export function quietPart(e: P.AgentEntry): boolean {
  return !!e.goesOn && !e.text.trim() && !e.steps.length && !e.plan?.length && !e.failure;
}

// The engine appends notices separately while an existing agent entry keeps
// growing. Draw compaction receipts with that reply, never after its later work.
export function contextReceipts(entries: readonly P.Entry[]) {
  const byReply = new Map<string, P.NoticeEntry[]>();
  const attached = new Set<string>();
  let previous: P.AgentEntry | undefined;
  for (const e of entries) {
    if (e.type === 'agent') previous = e;
    if (e.type === 'user') previous = undefined;
    if (e.type !== 'notice' || e.notice !== 'context' || !previous) continue;
    if (!isCompaction(e)) continue;
    // Earlier engines only wrote the receipt after the running entry. Leave
    // unrelated notices and receipts on a different history page alone.
    if (e.relatedEntry ? previous.id !== e.relatedEntry : previous.at > e.at) continue;
    const group = byReply.get(previous.id) ?? [];
    group.push(e);
    byReply.set(previous.id, group);
    attached.add(e.id);
  }
  return { byReply, attached };
}

export interface HelperResult {
  key: string;
  agentId: string;
  step: P.Step;
  at: number;
}

// Keep the answer on its original step. Only its position in the conversation
// changes when the parent has moved on to another turn or is idle.
export function helperResults(entries: readonly P.Entry[]) {
  const byReply = new Map<string, HelperResult[]>();
  const between: HelperResult[] = [];
  const replies = new Set(entries.filter(e => e.type === 'agent').map(e => e.id));
  for (const e of entries) {
    if (e.type !== 'agent') continue;
    for (const step of e.steps) {
      if (step.kind !== 'agent' || step.parent || step.state === 'running') continue;
      // Older histories can record only the task and elapsed time. The
      // expandable helper row already shows both. Preserve timed hand-offs,
      // actual replies, remote results and all failure/stop explanations.
      if (step.state === 'ok' && !step.resultAt && !step.remote && !step.answer?.trim() && !step.why?.trim()) continue;
      const pos = step.resultAt;
      const at = pos?.at ?? step.startedAt + (step.ms ?? 0);
      const result = { key: 'result:' + e.id + ':' + step.id, step, agentId: e.agentId, at };
      // Older engines don't record a finish offset. Use the end of that reply.
      const id = pos ? pos.entryId : e.id;
      if (!id || !replies.has(id)) {
        between.push(result);
        continue;
      }
      const group = byReply.get(id) ?? [];
      group.push(result);
      byReply.set(id, group);
    }
  }
  for (const group of byReply.values()) group.sort((a, b) => a.at - b.at);
  between.sort((a, b) => a.at - b.at);
  return { byReply, between };
}
