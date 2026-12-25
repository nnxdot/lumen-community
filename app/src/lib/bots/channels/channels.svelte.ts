// A bot's channels, webhooks and repositories (docs/CHANNELS.md), read when its Settings open and kept by the engine's
// `channels`, `hook` and `hook.gone` events while they are open. Nothing runs while nothing changes.
import type { App } from '../../state/app.svelte';
import type { BotChannels, Hook } from '../../protocol/types';

export const chans = $state<{ by: Record<string, BotChannels>; hooks: Hook[]; address?: string; repos: Record<string, { repos: string[]; prefix: string }> }>({
  by: {},
  hooks: [],
  repos: {},
});

/** Reads a bot's channels, the webhooks and its repositories, and follows their changes; the returned function stops. */
export function follow(app: App, botId: string): () => void {
  if (!app.has('bot-channels')) return () => {};
  const e = app.engine;
  void e.call('channel.get', { botId }).then((c) => (chans.by[botId] = c)).catch(() => {});
  if (app.has('hooks'))
    void e
      .call('hook.list', {})
      .then((r) => {
        chans.hooks = r.hooks;
        chans.address = r.address;
      })
      .catch(() => {});
  if (app.has('bot-repos')) void e.call('bot.repos', { id: botId }).then((r) => (chans.repos[botId] = r)).catch(() => {});
  return e.listen((f) => {
    if (f.event === 'channels') chans.by[f.data.channels.botId] = f.data.channels;
    else if (f.event === 'hook') {
      const i = chans.hooks.findIndex((h) => h.id === f.data.hook.id);
      if (i >= 0) chans.hooks[i] = f.data.hook;
      else chans.hooks.push(f.data.hook);
    } else if (f.event === 'hook.gone') chans.hooks = chans.hooks.filter((h) => h.id !== f.data.id);
  });
}

/** Copies words to the clipboard; false where the system will not. */
export async function copy(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}
