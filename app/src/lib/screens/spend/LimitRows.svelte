<script lang="ts">
  // Round 26 (Sam's 37, drawing r26-notes/8-bars-usage.html, approved): an agent's limits, one row each: its label
  // ("5 hours", "Week", a model's own week by the model), its bar, its number and its own reset ("resets 3:32 PM",
  // "resets Fri 3:32 PM", "resets in 7 h 56 m" when close, "starts when you use it" for a window not begun). A group of
  // models (Antigravity's) has its own rows under its name. The usage pop-up and Spending's Limits draw the same rows;
  // `stack` puts each reset under its bar, for a narrow column. Left or Used is the device's choice (`used`).
  import type { Usage } from '../../protocol/types';
  import { byGroup, leftOf, windowsOf } from '../../usage';
  import { meterTone } from '../../words';
  import { WR26, resetOf, rowLabel } from '../../words-r26-usage';
  import { WUV } from '../../words-usage-view';
  import '../usage-rows.css';

  let { usage, used = false, now, stack = false, long = false }: { usage: Usage; used?: boolean; now: number; stack?: boolean; long?: boolean } = $props();
  const groups = $derived(
    byGroup(
      windowsOf(usage).map((w) => {
        const left = leftOf(w);
        const label = rowLabel(w);
        const reset = resetOf(w, left, now, usage.readAt ?? undefined);
        return { w, left, label, reset, tone: meterTone(left) };
      }),
      (x) => x.w,
    ),
  );
  const n = (left: number) => (used ? 100 - left : left);
</script>

<div class="lrows" class:stack>
  {#each groups as g (g.group ?? '')}
    {#if g.group}
      <div class="lrg" role="presentation" title={WR26.groupTip(g.group, g.models)}>
        <b class="ell">{g.group}</b>{#if g.models.length}<span class="lrgn num" aria-label={WUV.groupModels(g.models)}>{g.models.length}</span>{/if}
      </div>
    {/if}
    {#each g.items as x (x.w.name + (x.w.model ?? ''))}
      <div class="lrw" role="group" aria-label={WR26.rowLabel(g.group ? `${g.group}, ${x.label}` : WUV.long(x.w), n(x.left), used, x.reset)}>
        <span class="lrl" title={WUV.long(x.w)}>{x.label}</span>
        <span class="lrb" aria-hidden="true"><b class="mt-{x.tone}" style:transform="scaleX({n(x.left) / 100})"></b></span>
        <span class="lrp num mtx-{x.tone}" aria-hidden="true">{WR26.pct(n(x.left), used, long)}</span>
        <span class="lrr" class:none={!x.reset} aria-hidden="true">{#if x.reset}{x.reset}{/if}</span>
      </div>
    {/each}
  {/each}
</div>
