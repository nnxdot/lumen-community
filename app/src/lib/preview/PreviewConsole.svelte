<script lang="ts">
  // PANELS-30: what the page logged, newest last, with its errors in red and its warnings in amber; Add the errors to
  // the message (a file the agent reads), Clear, and Close. On a computer a drawer at the foot of the pane; on a phone
  // and the Fold the same list in a sheet (`sheet`). It keeps to the bottom while it is there, and stays where it was
  // put when scrolled up.
  import { tick } from 'svelte';
  import type { PreviewCtl } from './preview.svelte';
  import Icon from '../ui/Icon.svelte';
  import { WV } from '../words-preview';

  let { ctl, onclose, sheet = false }: { ctl: PreviewCtl; onclose: () => void; sheet?: boolean } = $props();
  let list: HTMLElement | undefined = $state();
  let stuck = true;
  $effect(() => {
    void ctl.log.length;
    if (stuck) void tick().then(() => list && (list.scrollTop = list.scrollHeight));
  });
  const ICON = { error: 'circle-x', warn: 'circle-alert', log: 'chevron-right', mark: 'refresh-cw' } as const;
  const errs = $derived(ctl.errorLines().length);
  function send() {
    if (ctl.sendErrors()) onclose();
  }
</script>

<section class="pvcons" class:insheet={sheet} aria-label={WV.console}>
  <div class="pvch">
    <b>{WV.console}</b>
    {#if ctl.errors}<span class="pvcn num">{ctl.errors}</span>{/if}
    <span class="sp"></span>
    {#if errs}<button class="btn sm pri k" onclick={send}>{WV.sendErrors}</button>{/if}
    <button class="btn sm out k" disabled={!ctl.log.length} onclick={() => ctl.clearLog()}>{WV.clearLog}</button>
    {#if !sheet}<button class="ib k" aria-label={WV.closeConsole} data-tip={WV.closeConsole} onclick={onclose}><Icon name="x" /></button>{/if}
  </div>
  <div class="pvcl" bind:this={list} onscroll={() => list && (stuck = list.scrollHeight - list.scrollTop - list.clientHeight < 8)}>
    {#if !ctl.log.length}
      <p class="pvce">{WV.nothingLogged}</p>
    {:else}
      {#each ctl.log as l (l.n)}
        {#if l.level === 'mark'}
          <p class="pvcm"><span>{l.text}</span></p>
        {:else}
          <p class="pvcr lv-{l.level}"><Icon name={ICON[l.level]} size={13} /><span>{l.text}</span></p>
        {/if}
      {/each}
    {/if}
  </div>
</section>
