<script lang="ts">
  // Round 19, lane addons-screens: the frame Lumen draws round an add-on's pane (Amendment 1: the add-on draws only its
  // page). A computer's pane: a 46 px bar with the pane's icon, its title, the add-on's name and Close, as Files' and
  // GitHub's. A phone's and a Fold's page: the place's nav row (Back at the left, 44 px keys). An inactive part says
  // why in words instead of drawing anything.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import type { AddonInfo, PartInfo } from './contract';
  import AddonFrame from './AddonFrame.svelte';
  import { partFields } from './store.svelte';
  import { deviceOf, forDevice } from './live.svelte';
  import { WAS } from './words';
  import './addons.css';

  let { mode, addon, partId, threadId, onClose, onPane }: { mode: 'pane' | 'page'; addon: AddonInfo; partId: string; threadId: string | null; onClose: () => void; onPane: (pid: string) => void } = $props();
  const app = useApp();
  const p0 = $derived(addon.parts.find((p) => p.id === partId && p.kind === 'pane') ?? null);
  let part = $state.raw<PartInfo | null>(null);
  $effect(() => {
    const p = p0;
    part = null;
    if (p) void partFields(app, addon, p.id).then((q) => (part = q));
  });
  const title = $derived(p0?.title || addon.name);
  const icon = $derived((p0?.icon ?? addon.icon)?.startsWith('icon:') ? (p0?.icon ?? addon.icon)!.slice(5) : 'layout-grid');
  const why = $derived(!p0 ? WAS.failed : !forDevice(p0, deviceOf(app)) ? WAS.off(addon.name) : !p0.active ? WAS.inactive(addon.name, p0.why) : null);
</script>

<section class="adv {mode}" aria-label={`${WAS.pane} · ${title}`} data-addon-pane="{addon.id}/{partId}">
  {#if mode === 'page'}
    <div class="pnav adnav">
      <div class="rowx">
        <button class="rb k" aria-label={WAS.back} onclick={onClose}><Icon name="chevron-left" size={19} /></button>
        <span class="ttl"><h1 class="ell">{title}</h1>{#if title !== addon.name}<small class="ell">{addon.name}</small>{/if}</span>
        <span class="adsp" aria-hidden="true"></span>
      </div>
    </div>
  {:else}
    <div class="adbar">
      <Icon name={icon} size={16} />
      <b class="adtitle ell">{title}</b>
      {#if title !== addon.name}<span class="adby ell">{addon.name}</span>{/if}
      <span class="sp"></span>
      <button class="ib k" aria-label={WAS.close} data-tip={WAS.close} onclick={onClose}><Icon name="arrow-right-to-line" /></button>
    </div>
  {/if}
  <div class="adbody">
    {#if why}
      <p class="adf-why" role="note">{why}</p>
    {:else if part}
      <AddonFrame {addon} {part} {threadId} fill {onPane} />
    {/if}
  </div>
</section>
