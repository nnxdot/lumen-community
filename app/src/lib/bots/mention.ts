// "@" in a thread's composer (docs/BOTS.md): the bots join the list, and a message that begins with "@<bot name>"
// asks that bot about the thread instead of going to its agent.
import type { App } from '../state/app.svelte';
import { bots } from './bots.svelte';

export interface BotItem {
  key: string;
  label: string;
  detail?: string;
  kind: 'bot';
}

/** The bots whose names begin with what was typed after "@". Reads the bots without making Lumi. */
export async function botItems(app: App, query: string): Promise<BotItem[]> {
  if (!app.has('bots')) return [];
  const b = bots(app);
  await b.load(true);
  const q = query.toLowerCase();
  return b.list.filter((x) => x.name.toLowerCase().startsWith(q)).map((x) => ({ key: 'b:' + x.id, label: '@' + x.name, detail: 'bot', kind: 'bot' as const }));
}

/** A message that begins with a bot's name goes to that bot (true); anything else is the thread's (false). */
export async function mentionBot(app: App, threadId: string, text: string): Promise<boolean> {
  if (!app.has('bots') || !text.startsWith('@')) return false;
  const b = bots(app);
  await b.load(true);
  const bot = addressedBot(text, b.list);
  if (!bot) return false;
  const rest = text.slice(bot.name.length + 1).trim();
  if (!rest) return false;
  await b.mention(bot.id, threadId, rest);
  return true;
}

export function addressedBot<T extends {name: string}>(text: string, list: readonly T[]) {
  const lower = text.toLowerCase();
  return [...list]
    .sort((x, y) => y.name.length - x.name.length)
    .find((x) => {
      const n = '@' + x.name.toLowerCase();
      return lower.startsWith(n) && (lower.length === n.length || /\s/.test(lower[n.length]));
    });
}
