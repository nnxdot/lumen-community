<script lang="ts">
  import { agentColour, agentKind } from '../agent-colour';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import brands from './profile-agents.json';
  import { summary, type Activity, type Sharing } from './profile';

  let { activity, sharing, byAgent, onColors }: {
    activity: Activity; sharing: Sharing; byAgent: boolean; onColors?: (value: boolean) => void;
  } = $props();
  const brandOf = (key: string) => Object.hasOwn(brands, key) ? brands[key as keyof typeof brands] : brands.other;
  const showAgent = $derived(sharing.agents && (onColors !== undefined || !!sharing.top));
  const colorDays = $derived(byAgent && showAgent && !!activity.top);
  const colorOf = (key: string) => agentKind(key) === 'other' ? brandOf(key)[1] : agentColour(key);
  let width = $state(0);
  let period = $state<number>();
  const weeks = $derived(period ?? (width >= 790 ? 52 : width >= 405 ? 26 : 13));
  let index = $state(0);
  let grid = $state<HTMLDivElement>();
  const report = $derived(summary(activity, sharing.daily ? weeks : 52));
  const selected = $derived(report.cells[index]);
  const scrollable = $derived(weeks * 15 + 5 > width);
  const short = new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 });
  $effect(() => {
    const pane = grid;
    const last = report.cells.length - 1;
    index = last;
    if (pane) pane.scrollLeft = pane.scrollWidth;
  });
  // Pointer capture keeps a drag active over the gaps. Hit test at the pointer,
  // since the event target stays on the day where the gesture began.
  function drag(event: PointerEvent) {
    const start = event.currentTarget as HTMLButtonElement;
    if (!grid || !start.hasPointerCapture(event.pointerId)) return;
    const cell = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>('button[data-day]');
    if (cell && grid.contains(cell)) index = Number(cell.dataset.day);
  }
  function move(event: KeyboardEvent, i: number) {
    const delta: Record<string, number> = { ArrowLeft: -7, ArrowRight: 7, ArrowDown: 1, ArrowUp: -1 };
    const by = delta[event.key];
    if (!by) return;
    event.preventDefault();
    grid?.querySelectorAll('button')[i + by]?.focus();
  }
</script>

<section class="activity" bind:clientWidth={width} aria-label="Reported token activity">
  <div class="line">
    <strong data-find="Token activity">Token activity</strong>
    {#if sharing.daily}
      <div class="range" role="group" aria-label="Activity period">
        {#each [4, 13, 26, 52] as n}
          <button class="k" aria-label={'Last ' + n + ' weeks'} aria-pressed={weeks === n} onclick={() => period = n}>{n}w</button>
        {/each}
      </div>
    {:else}
      <small>Last 52 weeks</small>
    {/if}
  </div>
  <div class="metrics">
    <div><b title={report.total.toLocaleString()}>{short.format(report.total)}</b><small>Tokens used</small></div>
    {#if sharing.daily}
      <div><b>{report.active}</b><small>Active days</small></div>
      <div><b>{report.streak}d</b><small>Current streak</small></div>
    {/if}
  </div>
  {#if sharing.daily}
    {#if onColors && sharing.agents && activity.top}
      <div class="range color-mode" role="group" aria-label="Color activity by">
        <button class="k" aria-pressed={!colorDays} onclick={() => onColors?.(false)}>Tokens</button>
        <button class="k" aria-pressed={colorDays} onclick={() => onColors?.(true)}>Top agent</button>
      </div>
    {/if}
    {#if scrollable}
      <small>Scroll sideways for more dates.</small>
    {/if}
    <div class="grid" class:short={weeks <= 13} class:scrollable bind:this={grid}>
      {#each report.cells as cell, i}
        {#if i % 7 === 0}<small>{cell.month}</small>{/if}
        {@const brand = colorDays && cell.top ? brandOf(cell.top) : null}
        {@const label = cell.label + ' · ' + cell.tokens.toLocaleString() + ' tokens' + (brand ? ' · ' + brand[0] : '')}
        <button class="cell t{cell.tone}" style:--day={colorDays && cell.top ? colorOf(cell.top) : undefined} aria-label={label} title={label} aria-pressed={index === i}
          data-day={i} tabindex={index === i ? 0 : -1}
          onpointerdown={event => {
            if (event.button !== 0 || !event.isPrimary) return;
            event.currentTarget.setPointerCapture(event.pointerId);
            index = i;
          }}
          onpointermove={drag} onclick={event => { if (!event.detail) index = i; }} onfocus={() => index = i}
          onkeydown={(event) => move(event, i)}></button>
      {/each}
    </div>
    <div class="line">
      <output title={selected?.tokens.toLocaleString()}>{selected?.label} · {short.format(selected?.tokens ?? 0)} tokens{#if showAgent && selected?.top} · {brandOf(selected.top)[0]}{/if}</output>
      {#if !colorDays}<small class="legend">Less{#each [0,1,2,3,4,5] as n}<i class="cell t{n}"></i>{/each}More</small>{/if}
    </div>
  {/if}
  {#if sharing.agents && activity.agents.length}
    <strong>By agent · 52 weeks</strong>
    {#each activity.agents as a}
      {@const brand = brandOf(a.name)}
      <div class="agent" style:--brand={colorOf(a.name)}>
        <div class="mark"><AgentIcon agentId={a.name} size={20}/></div>
        <b>{brand[0]}</b><span title={a.tokens.toLocaleString()}>{short.format(a.tokens)} tokens</span>
        <div class="bar" aria-hidden="true"><i style:width={100 * a.tokens / activity.total + '%'}></i></div>
      </div>
    {/each}
  {/if}
  {#if !activity.total}<small>No tokens reported in 52 weeks</small>{/if}
</section>

<style>
  .activity { min-width: 0; display: grid; grid-template-columns: minmax(0,1fr); gap: 8px; padding-top: 12px; border-top: 1px solid var(--color-rule); }
  output { font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
  .line,.metrics,.legend { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; justify-content: space-between; }
  .range { display: grid; grid-template-columns: repeat(4, minmax(44px, 1fr)); padding: 4px; border-radius: var(--radius-pill); background: var(--color-hov); }
  .activity .range > button { justify-self: stretch; display: inline-flex; align-items: center; justify-content: center; text-align: center; padding: 6px 10px; line-height: 1.25; min-height: 32px; border-radius: inherit; color: var(--color-m1); font-size: 12px; font-weight: 600; }
  .activity .range button[aria-pressed=true] { background: var(--color-g); color: var(--color-acc-tx); box-shadow: 0 1px 4px var(--color-rule); }
  small,output { font-size: 12px; color: var(--color-m1); }
  .metrics { justify-content: flex-start; margin-block: 4px; padding: 10px; background: var(--color-hov); border-radius: var(--radius-12); }
  .metrics div { flex: 1 1 72px; min-width: 0; overflow-wrap: anywhere; }
  .metrics div + div { padding-left: 12px; border-left: 1px solid var(--color-rule); }
  .metrics b { display: block; font-size: 20px; font-variant-numeric: tabular-nums; }
  .color-mode { grid-template-columns: repeat(2, minmax(0, 1fr)); justify-self: start; }
  .range { max-width: 100%; }
  .activity .color-mode > button { padding-inline: 12px; }
  @media (pointer: coarse) {
    .activity .range > button { min-height: 44px; }
  }
  .grid { user-select: none; display: grid; grid-auto-flow: column; grid-auto-columns: 12px; grid-template-rows: auto repeat(7,12px); gap: 3px; padding: 4px; overflow: auto; }
  .grid.short { grid-auto-columns: minmax(12px, 30px); grid-template-rows: auto repeat(7, 18px); }
  .grid .cell { touch-action: pan-y pinch-zoom; }
  .grid.scrollable .cell { touch-action: auto; }
  .grid small { white-space: nowrap; }
  .cell { padding: 0; background: var(--color-rule); border-radius: var(--radius-3); }
  .cell[aria-pressed=true],.cell:focus-visible { outline: 2px solid var(--color-tx); outline-offset: 1px; }
  .legend { gap: 3px; }
  .legend i { width: 10px; height: 10px; }
  .t1 { background: color-mix(in srgb,var(--day,var(--color-acc-tx)) 20%,var(--color-rule)); }
  .t2 { background: color-mix(in srgb,var(--day,var(--color-acc-tx)) 40%,var(--color-rule)); }
  .t3 { background: color-mix(in srgb,var(--day,var(--color-acc-tx)) 60%,var(--color-rule)); }
  .t4 { background: color-mix(in srgb,var(--day,var(--color-acc-tx)) 80%,var(--color-rule)); }
  .t5 { background: var(--day,var(--color-acc-tx)); }
  .agent { display: grid; grid-template-columns: 32px minmax(0,1fr) auto; gap: 5px 10px; align-items: center; margin-block: 4px; }
  .mark { grid-row: 1/3; display: grid; place-items: center; width: 32px; height: 32px; background: color-mix(in srgb,var(--brand) 15%,var(--color-g)); border-radius: var(--radius-8); }
  .agent b { overflow-wrap: anywhere; }
  .agent span { color: var(--color-m1); font-variant-numeric: tabular-nums; }
  .bar { grid-column: 2/-1; height: 5px; border-radius: var(--radius-pill); background: var(--color-rule); }
  .bar i { display: block; height: 100%; min-width: 3px; border-radius: inherit; background: var(--brand); }
</style>
