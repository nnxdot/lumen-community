import type { AgentEntry, Entry } from '../protocol/types';
import { sameDay } from './when';

// Older engines stored these notices without an entry ID.
export function liveWorkingNotice(e: Entry, agent?: Pick<AgentEntry, 'id' | 'state' | 'at' | 'text'>) {
  if (e.type !== 'notice' || e.bot?.kind !== 'working') return true;
  return agent?.state === 'working' && !agent.text.trim() &&
    (e.bot.entryId ? e.bot.entryId === agent.id : e.at >= agent.at);
}

// Only combine consecutive, identical watch events. Retain every original ID for search.
export function groupAlerts(entries: Entry[]) {
  const items: Entry[] = [];
  const runs = new Map<string, Entry[]>();
  const parent = new Map<string, string>();
  for (const e of entries) {
    const prev = items.at(-1);
    if (prev?.type === 'notice' && e.type === 'notice' && e.bot?.threadId && prev.bot &&
        ['needs', 'failed', 'finished'].includes(e.bot.kind) && e.bot.kind === prev.bot.kind &&
        e.bot.threadId === prev.bot.threadId && e.bot.botId === prev.bot.botId &&
        e.bot.title === prev.bot.title && e.bot.text === prev.bot.text && e.detail === prev.detail &&
        sameDay(prev.at, e.at)) {
      const group = runs.get(prev.id) ?? [prev];
      group.push(e);
      runs.set(prev.id, group);
      parent.set(e.id, prev.id);
    } else items.push(e);
  }
  return {items, runs, parent};
}
