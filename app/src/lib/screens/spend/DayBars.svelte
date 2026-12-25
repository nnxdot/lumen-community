<script lang="ts">
  import { inspect } from './inspect';
  // The month by day: one bar for each day so far, the days still to come as a faint base, today's bar in the accent.
  // Bars are as tall as their dollars (or their tokens, in a month where no agent said money). Under the chart, one
  // line says the chosen day (today at first): a pointer over a bar, a tap, or the arrow keys choose another. Nothing
  // moves by itself.
  import type * as P from '../../protocol/types';
  import { WSP, tok, usd } from './words-spend';
  import { WSP2 } from './words-spend-more';

  // r11-more: `tokens`, the bars and the day's words in tokens whatever was said in money (Spending's switch).
  let { days, now, touch = false, tokens = false }: { days: P.SpendDay[]; now: number; touch?: boolean; tokens?: boolean } = $props();
  const toks = (s: P.SpendSum) => s.input + s.output + s.cacheRead + s.cacheWrite;
  const money = $derived(!tokens && days.some((d) => d.usd > 0));
  const val = (d: P.SpendDay) => (money ? d.usd : toks(d));
  const top = $derived(Math.max(1e-9, ...days.map(val)));
  // The whole month: the days to come drawn as empty slots after today.
  const length = $derived.by(() => {
    const first = new Date(days[0]?.day ?? now);
    return new Date(first.getFullYear(), first.getMonth() + 1, 0).getDate();
  });
  const slots = $derived(Array.from({ length }, (_, i) => days[i] ?? null));
  let chosen = $state<number | null>(null);
  const at = $derived(chosen ?? days.length - 1);
  const line = $derived.by(() => {
    const d = days[at];
    if (!d) return '';
    if (!d.replies) return WSP.dayNone(d.day);
    return tokens ? WSP2.dayTipTok(WSP.dayShort(d.day), d.replies, toks(d)) : d.usd > 0 ? WSP.dayTip(d.day, d.usd, d.replies) : WSP.dayTipTokens(d.day, d.replies, toks(d));
  });
  // The marks under the chart: the 1st, then every 7 days.
  const marks = $derived(Array.from({ length }, (_, i) => i).filter((i) => i % 7 === 0));
  function key(e: KeyboardEvent) {
    const n = days.length;
    let k = at;
    if (e.key === 'ArrowLeft') k = Math.max(0, at - 1);
    else if (e.key === 'ArrowRight') k = Math.min(n - 1, at + 1);
    else if (e.key === 'Home') k = 0;
    else if (e.key === 'End') k = n - 1;
    else return;
    e.preventDefault();
    chosen = k;
    (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('.dbb')[k]?.focus();
  }
</script>

<div class="dbars" class:sptouch={touch}>
  <div class="dbtop num" aria-hidden="true">{money ? usd(top) : tokens ? tok(top) : ''}</div>
  <div class="dbplot" use:inspect={(index) => chosen = index} role="toolbar" aria-orientation="horizontal" aria-label={WSP.byDay} tabindex="-1" style:grid-template-columns="repeat({length}, minmax(0, 1fr))" onkeydown={key}>
    {#each slots as d, i (i)}
      {#if d}
        <button
          class="dbb"
          class:on={i === at}
          class:today={i === days.length - 1}
          class:zero={!val(d)}
          tabindex={i === at ? 0 : -1}
          aria-label={!d.replies ? WSP.dayNone(d.day) : tokens ? WSP2.dayTipTok(WSP.dayShort(d.day), d.replies, toks(d)) : d.usd > 0 ? WSP.dayTip(d.day, d.usd, d.replies) : WSP.dayTipTokens(d.day, d.replies, toks(d))}
          onpointerenter={touch ? undefined : () => (chosen = i)}
          onclick={() => (chosen = i)}
        ><b style:--day-delay="{Math.min(i * 36, 540)}ms" style:transform="scaleY({Math.max(val(d) ? 0.03 : 0, val(d) / top)})"></b></button>
      {:else}
        <span class="dbb to" aria-hidden="true"></span>
      {/if}
    {/each}
  </div>
  <div class="dbx num" aria-hidden="true">
    {#each marks as i (i)}<span style:left="{((i + 0.5) / length) * 100}%">{i + 1}</span>{/each}
  </div>
  <p class="dbline num" aria-live="polite">{line}</p>
</div>
