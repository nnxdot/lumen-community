// R25-WAKE.md: whether a thread's reply ends with "Waiting on its helpers": the thread's last reply, the thread idle
// with its attention `working` (helpers it started work after its turn ended), and `waitingOn` counting them.
import type { NoticeEntry, ThreadShell, WaitingOn } from '../protocol/types';
import { WWK } from '../words-r25-wake';

export function waitsOnHelpers(s: ThreadShell | undefined, lastAgentId: string | undefined, entryId: string): WaitingOn | undefined {
  if (!s || s.run === 'working' || s.attention.kind !== 'working' || !s.waitingOn?.agents) return undefined;
  return lastAgentId === entryId ? s.waitingOn : undefined;
}

/** The notice line's words in one sentence, as it reads ("Codex finished · Gemini on workpc failed · told Claude
 *  Code"), for its name to a screen reader; a notice without its helpers says its own sentence. */
export function toldText(e: NoticeEntry, agent: string): string {
  const hs = e.helpers ?? [];
  if (!hs.length) return e.detail || WWK.told(agent);
  return [...hs.map((h) => `${h.name}${h.computer ? ` ${WWK.on(h.computer)}` : ''} ${WWK.outcome(h.outcome)}`), WWK.told(agent)].join(' · ');
}
