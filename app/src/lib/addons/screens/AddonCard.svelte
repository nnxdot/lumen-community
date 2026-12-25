<script lang="ts">
  // Round 19, lane addons-screens (ADDONS.md §3.1 card): a fenced block ```addon:<addon id>/<card id>``` in a reply,
  // drawn by the add-on's card in the frame Lumen draws for every visual (its head, its border, its keys), the block's
  // text given to the card as `lumen.block`. While the reply is still being written the card waits ("Drawing"), so
  // the frame is made once, when the block is whole. An add-on that isn't here, is off on this device or isn't active
  // says so in words, with the block's text kept below.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import VisualCard from '../../markdown/VisualCard.svelte';
  import AddonFrame from './AddonFrame.svelte';
  import { addons, addonOf, deviceOf, forDevice, shownHere } from './live.svelte';
  import { partFields } from './store.svelte';
  import type { PartInfo } from './contract';
  import { WAS } from './words';
  import { openAddonPane } from './panes.svelte';
  import './addons.css';

  let { lang, v, thread, open = false }: { lang: string; v: string; thread?: string; open?: boolean } = $props();
  const app = useApp();
  const ref = $derived(/^addon:([a-z0-9-]{2,40})\/([a-z0-9-]{1,40})$/.exec(lang.trim().toLowerCase()));
  const a = $derived.by(() => {
    void addons.v;
    return ref ? addonOf(ref[1]) : null;
  });
  const p0 = $derived(a && ref ? (a.parts.find((x) => x.kind === 'card' && x.id === ref[2]) ?? null) : null);
  let part = $state.raw<PartInfo | null>(null);
  $effect(() => {
    const x = a,
      p = p0;
    part = null;
    if (x && p) void partFields(app, x, p.id).then((q) => (part = q));
  });
  let el: HTMLElement | undefined = $state();
  // The reply's entry, from the message it is drawn in (Conversation's `data-cx="m:<id>"`).
  const entryId = $derived(el?.closest('[data-cx^="m:"]')?.getAttribute('data-cx')?.slice(2) ?? undefined);
  const why = $derived.by(() => {
    if (app.guest) return WAS.guest;
    if (!ref) return null;
    if (!a) return WAS.notFound(ref[1]);
    if (!p0) return WAS.noCard(a.name, ref[2]);
    if (!shownHere(app, a) || !forDevice(p0, deviceOf(app))) return WAS.off(a.name);
    if (!p0.active) return WAS.inactive(a.name, p0.why);
    return null;
  });
  let h = $state(0);
</script>

<div class="adcard" bind:this={el}>
  {#if why || !a || !p0}
    <div class="adc-off" role="note"><Icon name="circle-alert" size={14} /><span>{why ?? WAS.failed}</span></div>
    <pre class="adc-raw"><code>{v}</code></pre>
  {:else}
    <VisualCard icon={a.icon?.startsWith('icon:') ? a.icon.slice(5) : 'vz-html'} kind="addon" title={p0.title || a.name} meta={WAS.byAddon(a.name)} expand={false} flush>
      {#snippet keys()}<span class="vc-tag"><Icon name="vz-lock" size={12} />{WAS.runsHere}</span>{/snippet}
      {#snippet children()}
        {#if open || !part}
          <div class="adc-wait" style:height="{Math.max(60, Math.min(600, p0.height ?? 160))}px" aria-busy="true"><span>{WAS.cardWaits}</span></div>
        {:else}
          <AddonFrame addon={a} {part} threadId={thread ?? null} block={{ text: v, ...(thread ? { threadId: thread } : {}), ...(entryId ? { entryId } : {}) }} bind:height={h} onPane={(pid) => openAddonPane(app, a.id, pid, thread ?? null)} />
        {/if}
      {/snippet}
    </VisualCard>
  {/if}
</div>
