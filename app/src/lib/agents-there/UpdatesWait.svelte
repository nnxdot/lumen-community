<script lang="ts">
  // Round 27 (lane updates, Sam's 59; drawing r27-notes/3-foot-updates, "While updates wait"): in Settings, About,
  // while this device has put the updates off (Not now), until when and what is ready, with Resume to bring the update
  // key back now. Nothing while none wait.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { resume, waitingNow } from './snooze.svelte';
  import { WR27U } from '../words-r27-updates';
  import './agentsview.css';

  let { bare = false }: { bare?: boolean } = $props();
  const app = useApp();
  const w = $derived(waitingNow(app));
  const head = $derived(w.s ? (w.s.until === undefined ? WR27U.skipped(w.s.build) : WR27U.waitUntil(w.s.until, Math.max(app.minute, Date.now()))) : '');
  const names = $derived(
    w.items.slice(0, 2).map((i) => {
      const to = i.kind === 'agent' ? (i.to ?? '') : i.toBuild ? WR27U.build(i.toBuild) : (i.to ?? '');
      return to ? `${i.name} ${to}` : i.name;
    }),
  );
  const line = $derived(w.s ? WR27U.ready(names, Math.max(0, w.items.length - names.length)) + (w.s.until === undefined ? ` ${WR27U.skipLine}` : '') : '');
</script>

{#if w.on && w.s}
  <div class="upd-wait" class:card={!bare} class:ubare={bare} role="status" data-not-now={w.s.for}>
    <span class="upd-wic" aria-hidden="true"><Icon name={w.s.until === undefined ? 'ban' : 'moon'} size={17} /></span>
    <span class="upd-ww"><b>{head}</b><span class="num">{line}</span></span>
    <button class="btn out k" data-tip={WR27U.resumeTip} onclick={resume}>{WR27U.resume}</button>
  </div>
{/if}
