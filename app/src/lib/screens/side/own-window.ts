// The page of a thread or a side chat in a window of its own (round 9: THREAD-47, SHELL-10, PANELS-51, PLATFORM-09):
// `?window=thread&id=…` or `?window=side&id=…`, the id the thread's (round 16: `?window=gh&id=…`, a GitHub link's).
// One App on this window's own engine (the app's own connection for this window; in a browser the page's engine, for
// the checkers), showing that thread or its side chat (or the link's page) and nothing else. Loaded only by such a page.
import type { Component } from 'svelte';
import { App } from '../../state/app.svelte';
import { pickEngine } from '../../engine';
import { inTauri } from '../../engine/in-tauri';
import OneWindow from './OneWindow.svelte';

export type Own = { C: Component<{ app: App; kind: 'thread' | 'side'; id: string }>; props: { app: App; kind: 'thread' | 'side'; id: string } };

export async function ownWindow(search: URLSearchParams): Promise<Own | null> {
  const kind = search.get('window');
  const id = search.get('id');
  // r27-computer (76): the ring round the screen and the pill while an agent uses the computer (no thread id).
  if (kind === 'computer-ring' || kind === 'computer-pill') {
    const { default: C } = await import('../../computer/ComputerOverlay.svelte');
    return { C: C as unknown as Own['C'], props: { kind } as unknown as Own['props'] };
  }
  if ((kind !== 'thread' && kind !== 'side' && kind !== 'gh') || !id) return null;
  const engine = inTauri() ? new (await import('./window-engine')).WindowEngine() : pickEngine(search).engine;
  const app = new App(engine, search, {});
  // Round 16 (ghlinks): a GitHub link's page in a window of its own (`?window=gh&id=<the link, as hex>`).
  if (kind === 'gh') {
    const { default: GhWindow } = await import('../git/GhWindow.svelte');
    return { C: GhWindow as unknown as Own['C'], props: { app, kind: 'thread', id } };
  }
  return { C: OneWindow as Own['C'], props: { app, kind, id } };
}
