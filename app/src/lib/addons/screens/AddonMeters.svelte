<script lang="ts">
  // Round 19, lane addons-screens (ADDONS.md §3.1 usage): an add-on's meter (a credit, a quota) beside the agents'
  // usage, drawn the way each place draws an agent's: a row of the usage card (the computer's pop-over, a phone's and a
  // Fold's Machines page), a section of the full view, a mark in the list's foot (a computer and an open Fold). Its
  // figures come from the add-on's logic as `addon.usage` events; a meter that has not answered yet isn't drawn.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { meterTone } from '../../words';
  import { WUV } from '../../words-usage-view';
  import { usagePop } from '../../state/usage.svelte';
  import { addons, partsHere } from './live.svelte';
  import { WAS } from './words';

  let { mode }: { mode: 'card' | 'view' | 'marks' } = $props();
  const app = useApp();
  const fig = (n: number) => (Math.abs(n) >= 100 ? Math.round(n).toLocaleString('en') : String(+n.toFixed(2)));
  const rows = $derived(
    partsHere(app, 'usage')
      .map(({ a, p }) => {
        const u = addons.usage[`${a.id}/${p.id}`];
        if (!u || !(u.limit > 0) || !Number.isFinite(u.used)) return null;
        const left = Math.max(0, Math.min(100, Math.round(100 - (100 * u.used) / u.limit)));
        const icon = (p.icon ?? a.icon)?.startsWith('icon:') ? (p.icon ?? a.icon)!.slice(5) : 'layout-grid';
        return { k: `${a.id}/${p.id}`, name: p.label || p.title || a.name, icon, left, tone: meterTone(left), u, words: WAS.meter(p.label || p.title || a.name, fig(u.used), fig(u.limit), u.unit ?? '') };
      })
      .filter((x) => !!x),
  );
  const shown = $derived(usagePop.shown);
  const now = $derived.by(() => {
    void addons.usage;
    return Date.now();
  });
</script>

{#if mode === 'marks'}
  {#each rows as r (r.k)}<span class="pl-u adm" role="img" aria-label={r.words}><span class="adm-ic"><Icon name={r.icon} size={13} /></span><i class="pl-bar"><b class="mt-{r.tone}" style:width="{r.left}%"></b></i></span>{/each}
{:else if mode === 'card'}
  {#each rows as r (r.k)}
    {@const n = shown === 'used' ? 100 - r.left : r.left}
    <div class="u adm" data-tip={r.words}>
      <span class="ell un"><Icon name={r.icon} size={13} />{r.name}</span>
      <span class="num mtx-{r.tone}">{n}%</span>
      <span class="bar"><b class="mt-{r.tone}" style:width="{n}%"></b></span>
    </div>
  {/each}
{:else}
  {#each rows as r (r.k)}
    {@const n = shown === 'used' ? 100 - r.left : r.left}
    {@const resets = r.u.resetsAt ? WUV.resets(r.u.resetsAt, now) : null}
    <section class="uva adm" aria-label={r.name}>
      <div class="uvn"><Icon name={r.icon} size={15} /><b class="ell">{r.name}</b></div>
      <div class="uvw">
        <span class="uvl">{WAS.usedOf(fig(r.u.used), fig(r.u.limit), r.u.unit ?? '')}</span>
        <span class="bar" aria-hidden="true"><b class="mt-{r.tone}" style:width="{n}%"></b></span>
        <span class="uvp mtx-{r.tone}">{shown === 'used' ? WUV.used(n) : WUV.left(n)}</span>
        {#if resets}<span class="uvs">{resets}</span>{/if}
      </div>
    </section>
  {/each}
{/if}
