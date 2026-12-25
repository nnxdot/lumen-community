<script lang="ts">
  // What the agent is doing now, in two or three lines, with Stop: the "is writing" pill opened (POLISH.md 71), and the
  // phone's small sheet it raises.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { doingNow, type Doing } from './writing';
  import { sidesOf } from './side/side.svelte';
  import { panelHelpers } from './steps/helper-wait';
  import { WE } from '../words-effects';

  let { id, doing, open = true, onClose, onStop }: { id: string; doing?: Doing; open?: boolean; onClose: () => void; onStop: () => void } = $props();
  const app = useApp();
  const d = $derived(doing ?? doingNow(app, id));
  const sides = sidesOf(app);
  const detail = $derived(open && app.detail?.id === id ? app.detail : undefined);
  const steps = $derived(detail?.lastAgent?.steps ?? []);
  const active = $derived(detail ? panelHelpers(steps, detail.entries, sides.byOwner.get(id) ?? []) : []);
  $effect(() => { if (open) sides.load(id); });
</script>

<div class="wnow">
  <span class="wnl">{WE.now}</span>
  <p class="wnx">
    {#if d.obj || d.verb}
      {#if d.verb}<b>{d.verb}</b>{#if d.obj}{' '}{/if}{/if}{#if d.obj}<span class:mono={d.mono}>{d.obj}</span>{/if}
    {:else}
      {WE.nothingYet}
    {/if}
  </p>
  <button class="btn out k wns" onclick={onStop}><Icon name="square" size={13} />{WE.stop}</button>
</div>
{#if active.length}
  {#await import('./steps/HelperPanel.svelte') then panel}
    <panel.default {id} phone={app.phone} {active} {steps} inlineClose={onClose} />
  {/await}
{/if}
