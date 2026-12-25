<script lang="ts">
  // Side by Side (SHELL-11, PANELS-50): up to four threads in the detail's place, each with its own message box, in
  // columns, or two by two (four always, three when asked or when columns would be too narrow). Round 12: the thread
  // list stays beside it, with its key at the bar's left (list-side.svelte.ts).
  // Round 28 (item 108, way B: tabs in the bar; drawing r28-notes/28-side-by-side-bar.html): the window's one bar
  // holds a tab per column (SplitTab.svelte), with + to add a thread from a short list under it, Columns or Grid once
  // there are three, and the lit key that closes Side by Side. The columns have no head of their own; a tab's menu
  // holds what the head did. Columns come in, go and change places with motion (side-motion.ts), and the tabs are
  // dragged to reorder them. The columns stay in the page in the order they came (a column moved is moved by CSS
  // `order`, never in the page), so a moved column keeps its scroll, its focus and its preview's page.
  import { tick } from 'svelte';
  import { Popover } from 'bits-ui';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { byKey } from '../../ui/input';
  import { dragRegion } from '../../shell/window.svelte';
  import SplitCell from './SplitCell.svelte';
  import SplitAdd from './SplitAdd.svelte';
  import SplitTab from './SplitTab.svelte';
  import TabAsk from './TabAsk.svelte';
  import ListKey from '../ListKey.svelte';
  import { MOST, split } from './split.svelte';
  import { cols, moved, placed, tabAsk } from './split-cols.svelte';
  import { colRects, slideCols, tabIn, tabOut, tabSlide } from './side-motion';
  import { sideSwitch } from '../bar/pane-motion.svelte';
  import { WSD } from './words-side';
  import { WS28 } from './words-r28-side';
  import './side.css';

  const app = useApp();
  // With one thread there is nothing beside it yet: the short list to add one opens at once.
  let adding = $state(split.ids.length === 1);
  let width = $state(1000);
  const ids = $derived(split.ids.filter((id) => app.shells.has(id) || !app.info));
  const n = $derived(ids.length);
  // Columns under 300 px would cut a message box's keys: three go two by two there.
  const grid = $derived(n === 4 || (n === 3 && (split.grid || width < 3 * 300 + 32)));
  // The columns in the order they came into the page (CSS `order` places them as the tabs are).
  let born: string[] = [];
  const dom = $derived.by(() => {
    born = [...born.filter((x) => ids.includes(x)), ...ids.filter((x) => !born.includes(x))];
    return born;
  });
  $effect(() => {
    if (split.ids.length >= MOST) adding = false;
  });
  // The chosen column: the one that was open as Side by Side began, then the one last pressed, typed in or added.
  let seen = 0;
  $effect(() => {
    const now = split.ids;
    if (now.length > seen && seen > 0) split.on = now.at(-1) ?? null;
    else if (!split.on || !now.includes(split.on)) split.on = now.find((x) => x === app.sel) ?? now[0] ?? null;
    seen = now.length;
  });

  let gridEl: HTMLElement | undefined = $state();
  // Columns that change places slide there: where each was is read before the page changes, then each slides from it.
  $effect.pre(() => {
    void split.ids.join();
    void grid;
    if (!gridEl) return;
    const before = colRects(gridEl);
    void tick().then(() => slideCols(gridEl, before));
  });

  const leave = () =>
    void sideSwitch(
      false,
      () => {
        const back = split.on;
        split.ids = [];
        if (back && back !== app.sel) app.openThread(back);
      },
      () => !document.querySelector('.sbs'),
    );
  const alone = (id: string) =>
    void sideSwitch(
      false,
      () => {
        split.ids = [];
        app.openThread(id);
      },
      () => !document.querySelector('.sbs'),
    );
  const out = (id: string) => {
    if (split.ids.length <= 1) return leave();
    split.ids = split.ids.filter((x) => x !== id);
  };
  const move = (id: string, by: number) => (split.ids = moved(split.ids, id, by));

  // Dragging a tab: past 5 px it follows the pointer along the bar, and the tabs and columns make way as it passes
  // each one's middle; let go, it settles into its place.
  let strip: HTMLElement | undefined = $state();
  let dragging = $state<string | null>(null);
  let justDragged = false;
  function press(e: PointerEvent, id: string) {
    if (e.button !== 0 || !strip) return;
    const btn = e.currentTarget as HTMLElement;
    const wrap = btn.closest<HTMLElement>('.sbtw');
    if (!wrap) return;
    const x0 = e.clientX;
    const grab = x0 - wrap.getBoundingClientRect().left;
    let on = false;
    justDragged = false;
    const moveTo = (ev: PointerEvent) => {
      if (!strip) return;
      if (!on) {
        if (Math.abs(ev.clientX - x0) < 5) return;
        on = true;
        dragging = id;
        wrap.classList.add('drag');
        try {
          btn.setPointerCapture(ev.pointerId);
        } catch {
          /* the pointer is gone */
        }
      }
      const box = strip.getBoundingClientRect();
      const left = Math.max(0, Math.min(box.width - wrap.offsetWidth, ev.clientX - box.left - grab));
      const mid = left + wrap.offsetWidth / 2;
      const others = [...strip.querySelectorAll<HTMLElement>(':scope > .sbtw')].filter((x) => x !== wrap && x.dataset.id);
      const to = others.filter((o) => o.offsetLeft + o.offsetWidth / 2 < mid).length;
      const next = placed(split.ids, id, to);
      if (next !== split.ids) split.ids = next;
      void tick().then(() => (wrap.style.translate = `${left - wrap.offsetLeft}px 0`));
      wrap.style.translate = `${left - wrap.offsetLeft}px 0`;
    };
    const up = () => {
      removeEventListener('pointermove', moveTo);
      removeEventListener('pointerup', up);
      removeEventListener('pointercancel', up);
      if (!on) return;
      justDragged = true;
      setTimeout(() => (justDragged = false), 0);
      dragging = null;
      const settle = wrap.animate([{ translate: wrap.style.translate || '0 0' }, { translate: '0 0' }], { duration: 180, easing: 'cubic-bezier(.23,1,.32,1)' });
      wrap.style.translate = '';
      void settle.finished.finally(() => wrap.classList.remove('drag'));
      split.on = id;
    };
    addEventListener('pointermove', moveTo);
    addEventListener('pointerup', up);
    addEventListener('pointercancel', up);
  }
  const subCls = $derived(byKey() ? 'pop still' : 'pop');
</script>

<div class="sbs sb28" class:dragging={!!dragging} bind:clientWidth={width}>
  <div class="dh sbh" data-tauri-drag-region={dragRegion}>
    <ListKey />
    <div class="sbts" bind:this={strip} role="group" aria-label={WS28.tabs}>
      {#each ids as id, i (id)}
        <div class="sbtw" class:on={split.on === id} data-id={id} animate:tabSlide in:tabIn out:tabOut>
          <SplitTab {id} first={i === 0} last={i === ids.length - 1} {press} dragged={() => justDragged} onAlone={() => alone(id)} onOut={() => out(id)} onMove={(by) => move(id, by)} />
        </div>
      {/each}
      {#if split.ids.length < MOST}
        <Popover.Root bind:open={adding}>
          <Popover.Trigger class="ib k sbplus" aria-label={WS28.add} data-tip={adding ? undefined : WS28.add}><Icon name="plus" /></Popover.Trigger>
          <Popover.Portal>
            <Popover.Content class={subCls + ' sbpop'} side="bottom" align="start" sideOffset={6} collisionPadding={8}>
              <SplitAdd pop onDone={() => (adding = false)} />
            </Popover.Content>
          </Popover.Portal>
        </Popover.Root>
      {/if}
    </div>
    <span class="sp" data-tauri-drag-region={dragRegion}></span>
    {#if n === 3}
      <div class="seg3 sbseg sbseg28" role="radiogroup" aria-label={WSD.sideBySide}>
        <button class="k" class:on={!split.grid} role="radio" aria-checked={!split.grid} aria-label={WSD.columns} data-tip={WSD.columns} onclick={() => (split.grid = false)}><Icon name="columns-2" size={14} /></button>
        <button class="k" class:on={split.grid} role="radio" aria-checked={split.grid} aria-label={WSD.grid} data-tip={WSD.grid} onclick={() => (split.grid = true)}><Icon name="grid-2x2" size={14} /></button>
      </div>
    {/if}
    <button class="ib k on sbleave" aria-pressed="true" aria-label={WSD.leave} data-tip={WSD.leave} onclick={leave}><Icon name="columns-2" /></button>
  </div>
  <div class="sbg" class:grid bind:this={gridEl}>
    {#each dom as id (id)}<SplitCell {id} order={split.ids.indexOf(id)} ring={cols.menu === id} onAlone={() => alone(id)} onOut={() => out(id)} />{/each}
  </div>
</div>
{#if tabAsk.rename && cols.apps[tabAsk.rename]}{#key tabAsk.rename}<TabAsk col={cols.apps[tabAsk.rename]} id={tabAsk.rename} what="rename" />{/key}{/if}
{#if tabAsk.del && cols.apps[tabAsk.del]}{#key tabAsk.del}<TabAsk col={cols.apps[tabAsk.del]} id={tabAsk.del} what="del" />{/key}{/if}
