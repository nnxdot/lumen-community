<script lang="ts">
  // THEMES.md, "The reset key": one key that always shows in plain style, whatever the theme. Its looks are its own
  // fixed styles (reset.css, colours written out on purpose, not the theme's tokens) and no theme's css layer can name
  // it (`.lumen-reset` is no theme hook). Shown floating after a theme was refused on this device or in a safe start.
  // Round 26 (lane look, item 52): no longer inline in Settings → Appearance, where picking Next does the same.
  import './reset.css';
  import { WT } from './words';

  type L = { safe: string | null; refused: string | null; reset(): Promise<void>; decide(force?: boolean): Promise<void> };
  let { looks, onclose }: { looks: L; onclose?: () => void } = $props();
  const why = $derived(looks.safe ? WT.safe[looks.safe] : looks.refused);
  async function back() {
    await looks.reset();
    onclose?.();
  }
  async function mine() {
    looks.safe = null;
    await looks.decide(true);
    onclose?.();
  }
</script>

<div class="lumen-reset lumen-reset-float" role="status" aria-live="polite">
  {#if why}<p class="lumen-reset-why">{why}</p>{/if}
  <div class="lumen-reset-row">
    <button type="button" class="lumen-reset-key" data-reset onclick={back}>{WT.reset}</button>
    {#if looks.safe}<button type="button" class="lumen-reset-key lumen-reset-quiet" onclick={mine}>{WT.showChosen}</button>{/if}
    <button type="button" class="lumen-reset-key lumen-reset-quiet" onclick={() => onclose?.()}>{WT.close}</button>
  </div>
</div>
