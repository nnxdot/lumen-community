// Round 26 (item 11): the words of the line above the message box that names the next thread that needs her, as a
// plain function (tests/thread-r26.test.ts): a request with what it asks ("Certael wants to run" and "npm test" in the
// code face), else what it is ("Muse's question").
import type { AttentionKind, RequestTool } from '../../protocol/types';

export function nextWords(
  agent: string,
  at: { kind: AttentionKind; tool?: RequestTool; detail?: string },
  ask: (agent: string, tool: RequestTool) => string,
  need: (agent: string, kind: AttentionKind) => string,
): { lead: string; what: string } {
  const d = at.detail?.trim();
  if (at.kind === 'request' && at.tool && d) return { lead: ask(agent, at.tool), what: d };
  return { lead: need(agent, at.kind), what: '' };
}
