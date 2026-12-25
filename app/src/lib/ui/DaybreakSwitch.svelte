<script lang="ts">
  import type { Agent } from '../protocol/types';
  import { program, programs, switchModel, type Program } from '../daybreak';
  import { effects } from '../effects.svelte';
  let { agent, model, pick }: { agent: Agent; model?: string; pick: (id: string) => void } = $props();
  const modes = $derived(programs(agent));
  const mode = $derived(program(model));
  function change(target?: Program) {
    const next = switchModel(agent, model, target);
    if (next || !target) pick(next ?? '');
  }
</script>

{#if modes.length}
  <div class="db-switch" class:animate={effects.moves}>
    <button type="button" class="k db-key" data-mi role="switch" aria-checked={!!mode}
      aria-label={'Daybreak ' + (mode ?? modes[0])}
      onclick={() => change(mode ? undefined : modes[0])}>
      {modes.length === 1 ? 'Daybreak ' + modes[0] : 'Daybreak'}
      <span class="track"><span class="sun"></span></span>
    </button>
    {#if modes.length > 1 && mode}
      <button type="button" class="k tier" data-mi onclick={() => change(mode === 'Blue' ? 'Red' : 'Blue')}
        aria-label={'Daybreak ' + mode + ', switch to ' + (mode === 'Blue' ? 'Red' : 'Blue')}>{mode} ⇄</button>
    {/if}
  </div>
{/if}

<style>
  .db-switch,.db-key { display:inline-flex; align-items:center; flex:none; gap:5px }
  .db-switch { margin-inline-start:auto; color:var(--color-m2); font-size:12px; font-weight:500; white-space:nowrap }
  .db-key,.tier { font:inherit; color:inherit; min-height:28px; padding:0; border:0; background:none }
  .db-key[aria-checked=true],.tier { color:var(--color-acc-tx) }
  .track { width:28px; height:16px; background:var(--color-ctl); border-radius:var(--radius-pill); padding:2px; overflow:hidden }
  .sun { display:block; width:12px; height:12px; border-radius:50%; background:var(--color-on-fill) }
  [aria-checked=true] .track { background:var(--color-acc) }
  [aria-checked=true] .sun { transform:translateX(12px) }
  @media (prefers-reduced-motion:no-preference) {
    .animate .track { transition:background .18s ease }
    .animate .sun { transition:transform .22s var(--ease-settle,ease) }
    .animate [aria-checked=true] .sun { animation:rise .26s ease-out }
  }
  @keyframes rise { 45% { translate:0 3px; scale:.86 } 76% { translate:0 -1px; scale:1.04 } }
  :global(.msheet) .db-key,:global(.msheet) .tier { min-height:44px }
</style>
