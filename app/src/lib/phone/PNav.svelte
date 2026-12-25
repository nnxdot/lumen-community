<script lang="ts">
  import { stepPage } from './actions';
  // An item page's top row. On a phone: Back, "1 of 2" with up and down through Needs you, or the title with a key
  // to the thread. On the Fold's right page: who and where, and Open thread.
  import { useApp } from '../state/context';
  import AgentPic from '../ui/AgentPic.svelte';
  import Icon from '../ui/Icon.svelte';
  import { age } from '../time';
  import { KEY_ICON, W, dot } from '../words';
  import { WP } from '../words-phone';
  import { bucketOf } from '../state/buckets';

  let { id, fold = false }: { id: string; fold?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const needs = $derived(app.need.filter((x) => x === id || (app.shells.get(x) && bucketOf(app.shells.get(x)!) === 'need')));
  const k = $derived(app.answers.has(id) ? -1 : needs.indexOf(id));
  const where = $derived(dot(app.agentName(s?.agentId), app.project(s?.projectId)?.name, app.machine(s?.machineId)?.name, s ? age(s.attention.at, app.minute) : ''));
</script>

<div class="pnav">
  <div class="rowx">
    {#if fold}
      <span class="who"><AgentPic agentId={s?.agentId} size={18} face="who" /><span class="wl">{where}</span></span>
      <button class="btn out k" onclick={() => app.toThread(id)}><Icon name={KEY_ICON.open} size={15} />{W.openThread}</button>
    {:else}
      <button class="rb k" aria-label={WP.back} onclick={() => app.back()}><Icon name="chevron-left" size={19} /></button>
      {#if k >= 0}
        <span class="mid">{WP.ofN(k + 1, needs.length)}</span>
        <span class="cap2">
          <button class="k" aria-label={WP.previous} aria-disabled={k === 0} onclick={() => stepPage(app, -1)}><Icon name="chevron-up" size={19} /></button>
          <button class="k" aria-label={WP.nextOne} aria-disabled={k === needs.length - 1} onclick={() => stepPage(app, 1)}><Icon name="chevron-down" size={19} /></button>
        </span>
      {:else}
        <span class="mid ell bidi" class:unt={!s?.title}>{s?.title || W.untitled}</span>
        <button class="rb k" aria-label={W.openThread} onclick={() => app.toThread(id)}><Icon name="message-square-text" size={19} /></button>
      {/if}
    {/if}
  </div>
</div>
