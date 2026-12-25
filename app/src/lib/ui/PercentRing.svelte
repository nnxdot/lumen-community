<script lang="ts">
  let { pct, label }: { pct: number; label: string } = $props();
</script>

<span class="dial" role="meter" aria-label={label} aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
  <svg width="42" height="42" viewBox="0 0 42 42" aria-hidden="true">
    <circle cx="21" cy="21" r="19" fill="var(--color-pop)" stroke="var(--color-rule)" stroke-width="4" />
    <circle cx="21" cy="21" r="19" fill="none" stroke="var(--color-meter-ok)" stroke-width="4" pathLength="100"
      stroke-dasharray="{pct} 100" transform="rotate(-90 21 21)" />
  </svg>
  <b>{Math.round(pct)}%</b>
</span>

<style>
  .dial svg, .dial b { grid-area: 1/1; }
  .dial b { font-size: 11px; }
  .dial {
    display: grid;
    place-items: center;
    width: 42px;
    height: 42px;
    border-radius: 50%;
    flex: none;
    font-weight: 650;
  }
</style>
