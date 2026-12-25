// Where each of voice's parts comes from, and its stylesheet (slots.svelte.ts loads this when a part is first shown,
// so none of it is in the app's first script).
import type { Component } from 'svelte';
import css from './voice.css?url';

export const LOAD = {
  dictate: () => import('./DictateKey.svelte'),
  read: () => import('./ReadKey.svelte'),
  reader: () => import('./Reader.svelte'),
  callkey: () => import('./CallKey.svelte'),
  room: () => import('./CallRoom.svelte'),
  sidebar: () => import('./SideCall.svelte'),
  entry: () => import('./CallEntry.svelte'),
  settings: () => import('./VoiceSettings.svelte'),
  botvoice: () => import('./BotVoice.svelte'),
} satisfies Record<string, () => Promise<{ default: Component<any> }>>;

let sheet: Promise<void> | null = null;
export function addSheet() {
  sheet ??= new Promise<void>((ok) => {
    const l = document.createElement('link');
    l.rel = 'stylesheet';
    l.href = css;
    l.onload = l.onerror = () => ok();
    document.head.append(l);
  });
  return sheet;
}
