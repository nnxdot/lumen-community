<script lang="ts">
  import { peek } from "./peek";
  // The phone: one page at a time. The list with its tab bar, or the page pushed on it (an item, its review or its
  // conversation); the sheets over them; toasts above the tab bar. Back pops a page and closes a sheet first, the
  // system's Back too.
  import { onMount } from 'svelte';
  import { useApp } from '../state/context';
  import { BotsPage, CommandMenu, SettingsPage, SchedulesPage, SpendPage, GitPlace, NewPage } from '../state/lazy.svelte';
  import { PSheets } from './lazy-phone.svelte';
  import Toast from './PToast.svelte';
  import PList from './PList.svelte';
  import PPage from './PPage.svelte';
  import { installPhone, slideIn } from './phone-root';
  import type { Shell } from '../shell/types';
  import VoiceSlot from '../voice/Slot.svelte';
  import GhPageSlot from '../screens/git/GhPageSlot.svelte';
  import { live as voiceLive } from '../voice/slots.svelte';

  let { shell, onLeave }: { shell?: Shell; onLeave?: (why: 'forgot' | 'removed' | 'unpaired' | 'demo') => void } = $props();
  const app = useApp();
  let root: HTMLDivElement | undefined = $state();
  const top = $derived(app.pstack.at(-1));
  // Round 19 (addfix): the page a block shows stays its own while the block goes. Popping the last page makes `top`
  // undefined before the old page is gone, and a child's effect (the composer's spend line) read `top.id` once more:
  // a TypeError in 1 run of 2 to 4 of r19phone. The last page shown is kept, never undefined.
  let last: NonNullable<typeof top> | undefined;
  const shown = $derived.by(() => (top ? (last = top) : last));
  // Round 25 (lane draft): New thread is a page of its own, over the list or a thread, as a thread's page is.
  const newShown = $derived(app.newOpen && !!app.newThread && !app.settingsTab);
  const pageKey = $derived(newShown ? 'new' : app.settingsTab ? 'settings' : app.view === 'bots' ? 'bots' : app.view === 'git' ? 'git' : top ? `${top.id}:${top.view}${top.review ? ':r' : ''}` : 'list');
  $effect(() => {
    if (app.settingsTab) void SettingsPage.get();
    if (app.nav === 'schedules') void SchedulesPage.get();
    if (app.nav === 'spend') void SpendPage.get();
    if (newShown) void NewPage.get();
  });
  // The direction of the last push or pop, for the slide: in from the right going in, from the left coming back.
  const motion = { was: 0, dir: 0 };
  $effect.pre(() => {
    const d = app.pstack.length + (app.settingsTab ? 1 : 0) + (app.view === 'git' ? 1 : 0) + (newShown ? 1 : 0);
    motion.dir = d > motion.was ? 1 : d < motion.was ? -1 : 0;
    motion.was = d;
  });
  let h: ReturnType<typeof installPhone> | undefined;
  // The sheets load with the first one asked for (and while the page is idle, lazy.svelte.ts).
  $effect(() => {
    if (app.sheet && !PSheets.c) void PSheets.get();
  });
  onMount(() => {
    h = installPhone(app, () => root);
    document.body.dataset.layout = 'phone';
    return () => {
      h?.destroy();
      if (document.body.dataset.layout === 'phone') delete document.body.dataset.layout;
    };
  });
  $effect(() => {
    void app.depth;
    h?.sync();
  });
</script>

<div class="ph" bind:this={root} data-dev="phone">
  {#key pageKey}
    <div class="page" use:peek={app} use:slideIn={motion.dir}>
      {#if newShown}
        {#if NewPage.c}<NewPage.c />{/if}
      {:else if app.settingsTab}
        {#if SettingsPage.c}<SettingsPage.c />{/if}
      {:else if app.view === 'bots'}
        {#if BotsPage.c}<BotsPage.c />{/if}
      {:else if app.view === 'git'}
        {#if GitPlace.c}<GitPlace.c />{/if}
      {:else if top && shown}
        <PPage id={shown.id} view={shown.view} asked={!!shown.review} />
      {:else if app.nav === 'schedules'}
        {#if SchedulesPage.c}<SchedulesPage.c />{/if}
      {:else if app.nav === 'spend'}
        {#if SpendPage.c}<SpendPage.c />{/if}
      {:else}
        <PList />
      {/if}
    </div>
  {/key}
  <GhPageSlot />
  {#await import('../addons-phone/Slot.svelte') then m}<m.default />{/await}
  {#if PSheets.c}<PSheets.c {shell} {onLeave} />{/if}
  {#if voiceLive.call}<VoiceSlot part="room" />{/if}
  <Toast />
</div>
{#if CommandMenu.c}
  <CommandMenu.c />
{/if}
