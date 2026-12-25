<script lang="ts">
  // Spending on a computer (SHELL-02). Round 26 (Sam's 28, "we can just have one Spending page"; drawing
  // r26-notes/4-spending.html, approved): one page that fills the window, with no list column and no list of pages.
  // Its bar is the places' title row (the place strip, Search and New thread) with the range (24 hours, 30 days, 90
  // days) and $ / Tokens at its right; both change the whole page. The list's foot (the usage marks, the update, the
  // machines and Settings) stays at the foot of the page. The budget's editor is a dialog over it.
  // Round 28 (Sam's 110, way A): the range moved onto the page, over the headline and chart it drives; $ / Tokens stays
  // in the bar. The budgets left the page for Settings → Spending (set in place there, Sam's 115), so no dialog.
  import { dragRegion } from '../../shell/window.svelte';
  import { useApp } from '../../state/context';
  import { WSP } from './words-spend';
  import Spending from './Spending.svelte';
  import UnitSwitch from './UnitSwitch.svelte';
  import PlaceBar from '../../places/PlaceBar.svelte';
  import ListFoot from '../../places/ListFoot.svelte';
  import './spend-r26.css';

  const app = useApp();
  const sp = app.spend;

  const r = $derived(sp.report);
</script>

<section class="spplace s26page" aria-label={WSP.title}>
  <div class="s26bar">
    <PlaceBar />
    <div class="s26ctl" data-tauri-drag-region={dragRegion}>
      <UnitSwitch report={r} />
    </div>
  </div>
  <div class="spscroll s26scroll">
    <Spending />
  </div>
  <div class="s26foot"><ListFoot /></div>
</section>
