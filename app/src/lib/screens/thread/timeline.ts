import type { Entry, NoticeEntry } from '../../protocol/types';
import type { ExchangeGroup } from './agent-questions';

type Event = Entry | ExchangeGroup;
export interface Marker { at: number; date: boolean; session?: string }

function localDay(at: number) {
  const d = new Date(at);
  return d.getFullYear() * 10000 + d.getMonth() * 100 + d.getDate();
}

export function dateLabel(at: number, now: number) {
  const today = new Date(now);
  if (localDay(at) === localDay(now)) return 'Today';
  today.setDate(today.getDate() - 1);
  if (localDay(at) === localDay(today.valueOf())) return 'Yesterday';
  return new Date(at).toLocaleDateString(undefined, { month:'short', day:'numeric', year:'numeric' });
}

// A pause is a reading break, not evidence that the provider lost its session.
// Advance only over visible entries, after folding and attaching receipts.
export function markerBefore(previous: Event | undefined, e: Event): Marker | undefined {
  const date = !previous || localDay(previous.at) !== localDay(e.at);
  const end = previous && previous.at + (previous.type === 'agent' ? previous.workedMs ?? 0 : 0);
  let session: string | undefined;
  if (e.type === 'notice') {
    if (e.notice === 'agent-changed') session = 'Agent switched';
    if (e.notice === 'engine-restarted') session = 'Engine restarted';
    if (e.notice === 'imported') session = 'Imported session';
    if (e.notice === 'turn-undone') session = 'Session reset';
  } else if (e.type === 'user' && !e.steered && end !== undefined && e.at - end >= 60 * 60_000) {
    session = 'Conversation resumed';
  }
  if (date || session) return { at:e.at, date, session };
}

export function isCompaction(e: NoticeEntry) {
  return e.notice === 'context' && (!!e.contextAt || /^Context (?:compacted|summarized)\b/i.test(e.detail ?? ''));
}

// Only show messages that precede the receipt. A running reply can now
// contain text written *after* compaction, even when its entry sorts before it.
export function priorPrompts(entries: readonly Entry[], receipt: NoticeEntry): string[] {
  const result: string[] = [];
  for (let i = entries.findIndex(e => e.id === receipt.id) - 1; i >= 0 && result.length < 3; i--) {
    const e = entries[i];
    if (e.type === 'notice' && isCompaction(e)) break;
    if (e.type !== 'user' || e.at > receipt.at || !e.text.trim()) continue;
    const t = e.text.trim();
    result.unshift(t.length > 320 ? t.slice(0, 320) + '…' : t);
  }
  return result;
}

// Keep the gap wider than the height change to avoid resize oscillation.
export function readingHeader(distanceFromEnd: number, compact: boolean) {
  return distanceFromEnd > (compact ? 28 : 90);
}
