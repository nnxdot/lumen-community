<script lang="ts">
  // Where a thread's side chat goes on a computer, beside the thread (ThreadPane), and where an answer used in the
  // thread from a side chat in a window of its own arrives. Nothing of the pane loads until it is first opened.
  import type { Component } from 'svelte';
  import type * as P from '../../protocol/types';
  import { useApp } from '../../state/context';
  import { inTauri } from '../../engine/in-tauri';
  import { sidePane } from './pane.svelte';
  import { sidesOf } from './side.svelte';
  import GistAsk from './GistAsk.svelte';
  import { inColumn } from './split.svelte';

  let { id }: { id: string } = $props();
  const app = useApp();
  const sides = sidesOf(app);
  const column = inColumn();
  $effect(() => {
    if (app.has('side-chats')) sides.load(id);
  });
  const side = $derived(!column && app.layout === 'computer' && sidePane.owner === id ? sides.shell(sidePane.side) : undefined);
  let C = $state.raw<Component<{ owner: string; side: P.ThreadShell }> | null>(null);
  $effect(() => {
    if (side && !C) void import('./SidePane.svelte').then((m) => (C = m.default));
  });
  // A side chat in a window of its own asks the main window to put an answer in this thread's message box.
  $effect(() => {
    if (!inTauri() || column) return;
    let stop: (() => void) | null = null;
    let gone = false;
    void import('@tauri-apps/api/event').then(async ({ listen }) => {
      const u = await listen<{ threadId: string; text: string }>('lumen-side-use', (ev) => {
        if (ev.payload.threadId !== id) return;
        const ta = document.querySelector<HTMLTextAreaElement>('.cwrap textarea');
        if (!ta) return;
        const had = ta.value.trimEnd();
        ta.value = had ? `${had}\n\n${ev.payload.text}` : ev.payload.text;
        ta.dispatchEvent(new Event('input', { bubbles: true }));
      });
      if (gone) u();
      else stop = u;
    });
    return () => {
      gone = true;
      stop?.();
    };
  });
</script>

{#if side && C}
  <C owner={id} {side} />
{/if}
{#if !column && app.layout === 'computer' && sidePane.owner === id && sidePane.side && !side}
  {@const sid = sidePane.side}
  {#key sid}{#await import('./SideLoading.svelte') then pending}<pending.default id={sid} touch={false} />{/await}{/key}
{/if}
{#if sidePane.gist === id && !column}<GistAsk {id} />{/if}
