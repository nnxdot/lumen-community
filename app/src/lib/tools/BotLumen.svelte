<script lang="ts">
  // "Let <name> use Lumen" (BOTS-64, docs/TOOLS.md): off, its jobs get none of Lumen's tools but its own way of
  // asking for a secret. Saved with the rest of the bot's settings. r22-reach (REACH.md, drawing set-bot): under it,
  // "Let <name> reach your other computers", one menu: Off, Read only (the default) or Read, send and start agents.
  import './tools.css';
  import './reach-part.css';
  import type { Access, BotReach, BotTalk } from '../protocol/types';
  import PickRow from '../screens/settings/PickRow.svelte';
  import { useApp } from '../state/context';
  import { WTL } from './words-tools';
  import { WRC } from './words-reach-computers';

  // `access` is kept for the callers; round 24 dropped the long help that named it (the row is one line now).
  let { talk = $bindable(), name }: { talk: BotTalk; name: string; access?: Access } = $props();
  const app = useApp();
  const on = $derived(!talk.lumenOff);
  const reach = $derived<BotReach>(talk.reachOthers ?? 'read');
  const reachOpts = (['off', 'read', 'full'] as const).map((id) => ({ id, label: WRC.bot[id][0], sub: WRC.bot[id][1] }));
  const who = $derived(name || 'it');
</script>

<!-- Round 24 (lane botset): rows inside the bot's "What it may do by itself" box, as its other rows. -->
<div class="tlbot">
  <button class="fl sw k b24row bswr" role="switch" aria-checked={on} onclick={() => (talk = { ...talk, lumenOff: on ? true : undefined })}>
    <span class="swt"><b>{WTL.botRow(name || 'it')}</b><span>{on ? WTL.allows : WTL.botOff(name || 'It')}</span></span>
    <span class="bx" class:on></span>
  </button>
</div>
{#if on && app.has('reach-computers')}
  <div class="tlbot tlreach">
    <PickRow
      label={WRC.botRow(who)}
      value={WRC.bot[reach][0]}
      options={reachOpts}
      chosen={reach}
      onPick={(id) => (talk = { ...talk, reachOthers: id === 'read' ? undefined : (id as BotReach) })}
      keyCls="rpk rpw"
    />
  </div>
{/if}
