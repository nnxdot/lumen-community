<script lang="ts">
  // UPDATES.md: the update at the sidebar's foot on a computer, beside Settings, only when there is something to say.
  // Round 9 (drawing polish10-computer p2): one small key, so the usage card and the Machines list never move when an
  // update arrives: "Restart to update" in the accent with "Build 8 is ready" in its tip; while it waits for the turns
  // to end, the same key resting with the wait in its tip; after an update, or a build put back by the guard, a quiet
  // "What changed" key with what happened in its tip, which opens About.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WU } from '../words-updates';
  import { restart, ups } from '../state/updates.svelte';

  let { mode }: { mode: 'fold' | 'combined' | 'notice' } = $props();
  const app = useApp();
  const st = $derived(app.has('updates') ? ups(app) : null);
  const s = $derived(st?.s ?? null);
  const ready = $derived(!!s?.setUp && s.carrier === 'app' && s.phase === 'ready' && !!s.offer && st?.shell?.canUpdate !== false);
  // In a browser (the demo) the page itself waits for the turns to end.
  $effect(() => {
    if (st?.waiting && app.working === 0 && !st.shell) void restart(app, 'now');
  });
  const about = () => app.openSettings('about');
</script>

<!-- The words stay in the page for a screen reader (role status); a pointer reads them in the key's tip. -->
<!-- Keep the restart lifecycle mounted while the desktop list owns the action. -->
{#if mode === 'combined'}
  <span class="updline sr" role="status">
    {#if st?.waiting}{WU.waiting}
    {:else if s?.wentBack}{WU.stripBack(s.wentBack.to)}
    {:else if s?.changed}{WU.stripChanged(s.changed.build)}{/if}
  </span>
{:else if mode === 'fold' && s && ready && s.offer}
  <span class="updline upk9w" role="status">
    <span class="sr">{st?.waiting ? WU.waiting : WU.stripReady(s.offer.build)}</span>
    {#if st?.waiting}
      <button class="btn out sm k upk9" aria-disabled="true" data-tip={WU.waiting}><Icon name="arrow-down" size={14} /><span class="ell">{WU.restart}</span></button>
    {:else}
      <button class="btn pri sm k upk9" data-tip={WU.stripReady(s.offer.build)} onclick={() => restart(app)}><Icon name="arrow-down" size={14} /><span class="ell">{WU.restart}</span></button>
    {/if}
  </span>
{:else if s?.wentBack}
  <span class="updline upk9w" role="status">
    <span class="sr">{WU.stripBack(s.wentBack.to)}</span>
    <button class="btn out sm k upk9 warn" data-tip={WU.stripBack(s.wentBack.to)} onclick={about}><Icon name="circle-alert" size={14} /><span class="ell">{WU.whatChanged}</span></button>
  </span>
{:else if s?.changed}
  <span class="updline upk9w" role="status">
    <span class="sr">{WU.stripChanged(s.changed.build)}</span>
    <button class="btn out sm k upk9 go" data-tip={WU.stripChanged(s.changed.build)} onclick={about}><Icon name="circle-check" size={14} /><span class="ell">{WU.whatChanged}</span></button>
  </span>
{/if}
{#if st?.asking && !app.settingsTab}{#await import('./settings/RestartAsk.svelte') then M}<M.default />{/await}{/if}
