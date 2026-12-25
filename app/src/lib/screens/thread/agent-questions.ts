import type { AgentEntry, Entry, NoticeEntry, Step } from '../../protocol/types';

export interface Exchange {
  note: NoticeEntry;
  prompt: string;
  answered: boolean;
}

export interface ExchangeGroup {
  type: 'exchanges';
  id: string;
  at: number;
  rows: Exchange[];
}

// Older engines carried a still-running ask_user across the answer. Correct
// only an unambiguous split in the loaded page, without editing stored history.
function priorQuestion(e: AgentEntry, at: number): Step | undefined {
  let found: Step | undefined;
  for (const s of e.steps) {
    if (s.kind !== 'tool' || s.parent || s.startedAt >= at || (s.state !== 'ok' && s.state !== 'running')) continue;
    if (!/^(?:Run )?(?:mcp__lumen__|mcp_lumen_)ask_user$/.test(s.title ?? '')) continue;
    if (found) return;
    found = s;
  }
  return found;
}

function oldPrompt(detail?: string): string | undefined {
  try {
    const args = JSON.parse(detail ?? '{}');
    const q = args.questions?.[0] ?? args;
    const text = q.question ?? q.prompt ?? q.text;
    if (typeof text === 'string') return text;
  } catch {
    // Argument previews can be truncated. Never show JSON as the question.
  }
}

// The engine links both receipts to the same destination turn. Agent names and
// arrival order can't identify a reply, especially with several helpers at once.
export function foldQuestions(entries: readonly Entry[]): (Entry | ExchangeGroup)[] {
  const out: (Entry | ExchangeGroup)[] = [];
  const requests = new Map<string, Exchange>();
  for (const note of entries) {
    if (note.type === 'agent') {
      const user = out.at(-1);
      const before = out.at(-2);
      if (user?.type === 'user' && user.steered == null && before?.type === 'agent' && before.goesOn && before.agentId === note.agentId) {
        const call = priorQuestion(note, user.at);
        // A positioned answer already came from the fixed engine. Any other
        // call carried across it belongs to a different question.
        const saved = call && before.steps.find(s => s.kind === 'tool' && s.answer === user.text);
        if (call && saved?.textAt == null && (!saved || !before.text.trim() && before.steps.length === 1)) {
          // When the agent had said nothing the engine already saved a
          // readable question in the preceding part. Keep that copy.
          if (!saved) {
            const question: Step = {
              id: call.id, kind: 'tool', state: 'ok', startedAt: call.startedAt,
              textAt: before.text.length, title: 'Question', detail: oldPrompt(call.detail), answer: user.text,
            };
            out[out.length - 2] = { ...before, steps: [...before.steps, question] };
          }
          out.push({ ...note, steps: note.steps.filter(s => s !== call) });
          continue;
        }
      }
    }
    if (note.type !== 'notice' || note.notice !== 'agent-question') {
      out.push(note);
      continue;
    }
    const detail = note.detail ?? '';
    const answered = /^Answered(?: · |$)/.test(detail);
    const key = note.relatedThread && note.relatedEntry && JSON.stringify([note.relatedThread, note.relatedEntry]);
    const request = key && requests.get(key);
    if (answered && request) {
      request.answered = true;
      continue;
    }

    // An answer can be on the newest page before its question is loaded.
    const row = { note, prompt: answered ? '' : detail.replace(/^(Sent|Asked) · /, ''), answered };
    if (key && !answered) requests.set(key, row);
    const last = out.at(-1);
    if (last?.type === 'exchanges') last.rows.push(row);
    else out.push({ type: 'exchanges', id: note.id, at: note.at, rows: [row] });
  }
  return out;
}
