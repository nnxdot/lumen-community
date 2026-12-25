<script lang="ts">
  // Schedules on a phone (one page: the list, a schedule, or making one) and on a Fold (`side`: the list on the left
  // page, the chosen schedule or the form on the right).
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WS } from '../words-schedules';
  import SchedList from './SchedList.svelte';
  import SchedDetail from './SchedDetail.svelte';
  import SchedEditor from './SchedEditor.svelte';
  import { pause } from './act';

  let { side }: { side?: 'left' | 'right' } = $props();
  const app = useApp();
  const sc = app.schedules;
  const n = $derived(sc.list?.length ?? 0);
  const fold = $derived(!!side);
  // svelte-ignore state_referenced_locally
  if (side !== 'right') void sc.opened();
  $effect(() => {
    if (side === 'right' && !sc.edit && sc.list?.length && (!sc.sel || !sc.get(sc.sel))) sc.sel = sc.list[0].id;
  });
  const showing = $derived(side === 'left' ? 'list' : sc.edit ? 'edit' : sc.sel && sc.get(sc.sel) ? 'detail' : fold ? 'none' : 'list');
  function back() {
    if (sc.edit) sc.edit = null;
    else if (sc.sel && !fold) sc.sel = null;
    else app.setNav('machines');
  }
</script>

<div class="psch" class:fold data-side={side}>
  {#if !(fold && showing === 'detail')}
  <div class="pschtop">
    {#if !fold || showing !== 'list'}
      {#if !(fold && showing === 'none')}<button class="rb k" aria-label={WS.back} onclick={back}><Icon name="chevron-left" size={19} /></button>{/if}
    {/if}
    <h1 class="ell">{showing === 'edit' ? (sc.edit?.id ? WS.editSchedule : WS.newSchedule) : WS.title}</h1>
    {#if showing === 'list'}
      {#if n}<button class="rb k" aria-label={sc.paused ? WS.resumeAll : WS.pauseAll} class:on={sc.paused} onclick={() => pause(app, undefined, !sc.paused)}><Icon name={sc.paused ? 'play' : 'circle-pause'} size={19} /></button>{/if}
      <button class="rb k" aria-label={WS.newSchedule} onclick={() => (sc.edit = {})}><Icon name="plus" size={19} /></button>
    {/if}
  </div>
  {/if}
  <div class="pschbody">
    {#if showing === 'list'}
      {#if sc.paused && n}<p class="schbanner"><Icon name="circle-pause" size={15} />{WS.pausedAll}</p>{/if}
      <SchedList compact />
    {:else if showing === 'detail'}
      {#key sc.sel}<SchedDetail id={sc.sel!} />{/key}
    {:else if showing === 'edit'}
      {#key sc.edit?.id}<SchedEditor id={sc.edit?.id} onDone={() => (sc.edit = null)} />{/key}
    {:else}
      <div class="none"><Icon name="calendar-clock" size={22} /><span>{n ? WS.pick : WS.empty[0]}</span></div>
    {/if}
  </div>
</div>
