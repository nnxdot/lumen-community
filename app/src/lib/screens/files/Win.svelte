<script lang="ts" generics="T">
  // Rows of one fixed height, only those near the view drawn: a folder of 50,000 files or a file of 30,000 lines is a
  // few dozen elements. It reads the scroller's place on scroll and on resize, and does nothing while neither moves.
  import type { Snippet } from 'svelte';

  let {
    items,
    h,
    scroller,
    row,
    key,
    over = 12,
    extra,
    minWidth,
    label,
    role,
  }: {
    items: readonly T[];
    h: number;
    scroller: HTMLElement | undefined;
    row: Snippet<[T, number]>;
    key: (item: T, i: number) => string | number;
    over?: number;
    /** Space under one row for the Files tree's expanded diff. */
    extra?: { index: number; height: number };
    /** The width the rows need (a file's longest line), so the scroller scrolls sideways. */
    minWidth?: string;
    label?: string;
    role?: string;
  } = $props();

  let el: HTMLDivElement | undefined = $state();
  let top = $state(0);
  let view = $state(600);
  let start = $state(0);

  function place() {
    if (!scroller || !el) return;
    start = el.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
    top = scroller.scrollTop;
    view = scroller.clientHeight;
  }
  $effect(() => {
    const s = scroller;
    if (!s) return;
    const on = () => {
      top = s.scrollTop;
    };
    s.addEventListener('scroll', on, { passive: true });
    const ro = new ResizeObserver(place);
    ro.observe(s);
    place();
    return () => {
      s.removeEventListener('scroll', on);
      ro.disconnect();
    };
  });
  // What is above the rows can change height (a section, a note): their place is read again when the rows change.
  $effect(() => {
    void items;
    place();
  });
  const rowY = (i: number) => i * h + (extra && i > extra.index ? extra.height : 0);
  function rowAt(y: number) {
    if (!extra || y < (extra.index + 1) * h) return y / h;
    if (y < (extra.index + 1) * h + extra.height) return extra.index + 0.5;
    return (y - extra.height) / h;
  }
  const a = $derived(Math.max(0, Math.floor(rowAt(top - start)) - over));
  const b = $derived(Math.min(items.length, Math.ceil(rowAt(top - start + view)) + over));
  const shown = $derived(items.slice(a, Math.max(a, b)).map((it, j) => ({ it, i: a + j })));

  /** Puts row `i` in view (a key moved onto it). */
  export function reveal(i: number) {
    if (!scroller || !el) return;
    place();
    const y = start + rowY(i);
    if (y < scroller.scrollTop) scroller.scrollTop = y;
    else if (y + h > scroller.scrollTop + scroller.clientHeight) scroller.scrollTop = y + h - scroller.clientHeight;
  }
</script>

<div class="fwin" bind:this={el} style:height="{rowY(items.length)}px" style:min-width={minWidth} aria-label={label} {role}>
  {#each shown as s (key(s.it, s.i))}
    <div class="fwr" style:transform="translateY({rowY(s.i)}px)" style:height="{h}px">{@render row(s.it, s.i)}</div>
  {/each}
</div>
