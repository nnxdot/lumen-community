<script lang="ts">
  // Round 19, lane addons-manage: what an add-on is, as the install card and the install page show it before she says
  // yes: its name and what it says it does, what it adds on each device, whether it runs code of its own, and its
  // permissions in plain words (ticks on the card, a list on an import, where nothing is granted).
  import Icon from '../ui/Icon.svelte';
  import type { AddonInfo } from './standin';
  import type { Tick } from './store.svelte';
  import { deviceWords, partsByDevice, partWords, WAD } from './words';
  import { iconOf } from './icon';
  import Perms from './Perms.svelte';

  let { addon: a, mode, keep = $bindable(new Set<Tick>()) }: { addon: AddonInfo; mode: 'tick' | 'read'; keep?: Set<Tick> } = $props();
  const groups = $derived(partsByDevice(a.parts));
  // Round 19 (addfix, item 9): a card's add-on isn't installed yet, so its `logic` may be unset; what it asks says it.
  // With code of its own the permission's row ("Run code of its own") says so; the line is for one with none.
  const hasLogic = $derived(!!a.logic || !!a.asked?.logic);
</script>

<div class="adi">
  <div class="adi-h">
    <span class="adm-ic" aria-hidden="true"><Icon name={iconOf(a.icon)} size={16} /></span>
    <span class="pn"><b class="bidi">{a.name}</b><span class="bidi">{[WAD.version(a.version), a.author ? WAD.by(a.author) : ''].filter(Boolean).join(' · ')}</span></span>
  </div>
  {#if a.description}<p class="adi-d bidi">{a.description}</p>{/if}
  <dl class="adi-parts">
    {#each groups as g (g.device)}
      <div class="adi-dg" data-device={g.device}><dt>{deviceWords(g.device)}</dt><dd>{g.parts.map(partWords).join('; ')}</dd></div>
    {/each}
  </dl>
  {#if !hasLogic}<p class="adm-logic" data-no-logic><Icon name="eye" size={14} />{WAD.noLogic}</p>{/if}
  {#if mode === 'read' && Object.keys(a.asked).length}<h5 class="adp-h">{WAD.importAsks}</h5>{/if}
  <Perms asked={a.asked} name={a.name} {mode} bind:keep />
</div>
