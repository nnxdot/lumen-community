<script lang="ts">
  // Where the keys were, once answered: what was decided, and what needs you next.
  import { useApp } from '../state/context';
  import AgentPic from '../ui/AgentPic.svelte';
  import Icon from '../ui/Icon.svelte';
  import { W, kindWord } from '../words';

  let { id, inThread = false }: { id: string; inThread?: boolean } = $props();
  const app = useApp();
  const a = $derived(app.answers.get(id));
  const s = $derived(app.shells.get(id));
  const next = $derived(a?.next ? app.nextNeed(id) : undefined);
  const ns = $derived(next ? app.shells.get(next) : undefined);
  const live = $derived(s?.run === 'working');
  // Your answer stays on the card in green (POLISH.md 24); a denial in its own quiet style, outlined, with the barred
  // circle in grey: it is a decision, not a fault.
  const no = $derived(!!a && (a.quiet ?? a.text.startsWith(W.denied)));
</script>

{#if a}
  <div class="after" data-thread={id} data-confirmation={a.pending?.id ?? 'retry'} class:ok={!no} class:no style:margin-bottom={inThread ? '18px' : null} role="status">
    {#if !no}<Icon name="check" size={15} class="okc" />{/if}
    {#if live}
      <AgentPic agentId={s?.agentId} size={16} face="mini" live seed={id + 'a'} />
    {:else if no}
      <Icon name="ban" size={16} />
    {/if}
    <!-- Round 24 (lane phone): "Press J" is a keyboard's, said only on a computer. -->
    <span>{#if a.pending?.type === 'question'}<span class="answered-question bidi">{a.pending.text}</span>{/if}{a.text}{#if a.next}{' '}<span class="nx">{ns ? W.next(app.agentName(ns.agentId), kindWord(ns.attention.kind), app.layout === 'computer') : W.nothingElse}</span>{/if}</span>
  </div>
{/if}

<style>
  .answered-question { display:block; font-weight:600; overflow-wrap:anywhere; }
</style>
