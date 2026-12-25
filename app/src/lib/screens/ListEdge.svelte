<script lang="ts">
  // Round 12 (lane r12-shell): the list's right edge on a computer, to make the list wider or narrower. A 9 px strip
  // over the list's 1 px rule: the resize pointer, the rule drawn darker under a mouse and while dragging, the app's
  // focus ring from the keyboard. ← and → move it 16 px, Home and End take it to its least and its most, a double
  // click puts the default back. The width is the person's, remembered for this window's size class (list-side), and
  // every place with a list column (Inbox, Threads, Review, Bots, Schedules, Spending, the Repository, a review's
  // files) reads it as --list-w.
  import { useApp } from '../state/context';
  import { detailLeast, listLayout, listLeast, listMost, listW, saveW, setListW, WLS } from './list-side.svelte';
  import '../styles/r12-shell.css';

  const app = useApp();
  const w = $derived(listLayout(app).w);
  const least = listLeast(app.os);
  const most = $derived(Math.max(least, Math.min(listMost(listW.win, least), listW.win - detailLeast(app))));
  const STEP = 16;
  let drag: { x: number; w: number; id: number } | null = null;

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    // A double click's second press is the reset's: no drag starts from it.
    if (e.detail > 1) return void e.preventDefault();
    drag = { x: e.clientX, w, id: e.pointerId };
    listW.drag = true;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    // No text is selected by the drag.
    e.preventDefault();
  }
  function move(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    setListW(Math.min(most, drag.w + e.clientX - drag.x), least, false);
  }
  function up(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    drag = null;
    listW.drag = false;
    saveW();
  }
  function key(e: KeyboardEvent) {
    let to: number | null | undefined;
    if (e.key === 'ArrowLeft') to = w - STEP;
    else if (e.key === 'ArrowRight') to = w + STEP;
    else if (e.key === 'Home') to = least;
    else if (e.key === 'End') to = most;
    else if (e.key === 'Enter') to = null;
    if (to === undefined) return;
    e.preventDefault();
    e.stopPropagation();
    setListW(to === null ? null : Math.min(most, to), least);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="lsedge"
  class:on={listW.drag}
  role="separator"
  aria-orientation="vertical"
  aria-label={app.nav === 'review' ? 'Resize Review list' : WLS.edge}
  aria-valuetext={Math.round(w * 100 / listW.win) + '% list width'}
  aria-valuenow={w}
  aria-valuemin={least}
  aria-valuemax={most}
  tabindex="0"
  data-tip={WLS.edge}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onlostpointercapture={up}
  ondblclick={() => setListW(null, least)}
  onkeydown={key}
></div>
