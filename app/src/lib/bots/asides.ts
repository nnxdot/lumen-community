import type { Entry, NoticeEntry } from '../protocol/types';

// Keep an orphan visible until its earlier page loads. Never attach to a different bot.
export function botAsides(entries: readonly Entry[]) {
  const roots = new Map<string,string>();
  const replies = new Map<string,NoticeEntry[]>();
  const nested = new Set<string>();
  for (const e of entries) {
    if (e.type !== 'notice' || e.bot?.kind !== 'answer') continue;
    if (!e.relatedEntry) roots.set(e.id,e.bot.botId);
    else if (roots.get(e.relatedEntry) === e.bot.botId) {
      const group = replies.get(e.relatedEntry) ?? [];
      group.push(e);
      replies.set(e.relatedEntry,group);
      nested.add(e.id);
    }
  }
  return {replies,nested};
}
