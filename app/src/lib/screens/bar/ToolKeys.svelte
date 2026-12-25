<script lang="ts">
  // The thread's tools as icon keys at the right of its bar, before More (round 11, lane r11-bar): one row of quiet
  // keys at one height, each lit while its pane shows. When the bar has no room for them beside a few letters of the
  // title (the title gives way first), they fold into More, where they show as items. Measured only when the bar
  // changes size: nothing runs while it does not.
  import { tick } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { inColumn } from '../side/split.svelte';
  import { toolBare, toolFold, toolsOf } from './tools.svelte';
  import { WB } from './words-bar';
  import { cap } from '../../words';

  let { id }: { id: string } = $props();
  const app = useApp();
  const column = inColumn();
  const tools = $derived(toolsOf(app, id, column));
  const n = $derived(tools.length);
  let el: HTMLElement | undefined = $state();
  /** The least of the title that shows before the keys fold. Round 14 (lane r14-thread, 1): the keys stay while they
   *  fit beside this much of it, so the bar keeps showing which pane is open (3) where a pane narrows it; with no chip
   *  beside a working title and the pill whole, a title of a usual length has its full room at 1,200 px. */
  const TITLE_LEAST = 64;
  const KEY = 28;
  const STEP = 2;
  /** Round 14 (3, take A): the keys sit in one soft group, 2 px in from its edge; with the Run key before it, a 1 px
   *  divider with 6 px each side sets Run apart (styles/r14-thread.css). */
  const GROUP = 4;
  const DIVIDER = 5;
  /** Round 15 (lane desk, item 7; docs/reports/R15-DESK.md): the project's name keeps its room before the title
   *  shortens (styles/r15-desk.css). While no pane is open the keys fold before the name is cut, so they count it at its
   *  own width up to its cap (20ch, about 165 px at 13 px); while one is, the keys stay to show which (round 14's 3)
   *  and the name gives way after the title, uncounted as before. */
  const PROJECT_MOST = 170;
  const lit = $derived(tools.some((t) => t.on));
  /** Round 26 (item 36, drawing 8-bars-usage.html, choice B): one switch, the open pane named. The open pane's key
   *  lifts onto the card ground with its name; in a narrow bar the name drops first (`toolBare`), then the keys fold
   *  into More as before. What the name adds to its key: its words, the 6 px before them and 4 px more padding. */
  const NAME_PAD = 10;

  function measure() {
    const bar = el?.parentElement;
    if (!el || !bar || !n) return;
    const cs = getComputedStyle(bar);
    const gap = parseFloat(cs.columnGap) || 8;
    let room = bar.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
    let parts = 0;
    let crumb = 0;
    let least = 0;
    for (const c of bar.children) {
      if (c === el) continue;
      const st = getComputedStyle(c);
      if (st.position === 'absolute' || st.display === 'none') continue;
      parts++;
      if (c.classList.contains('crumb') && c.classList.contains('c26')) {
        // Round 26 (item 34): the two-line head, its picture and a few letters of the title. The line under the title
        // (state and project; round 27, item 86: no agent): while no pane is open the keys fold before the project's name is cut, as round 15's
        // item 7 has it for the one-line head, so the state's word and the name (to its cap; its dot is in its box)
        // are counted. With a pane open the line gives way with the title.
        const pic = c.firstElementChild;
        const state = c.querySelector<HTMLElement>('.c26s > .c26st');
        const name = c.querySelector<HTMLElement>('.c26s > .cp');
        const line = lit || !name ? 0 : (state ? state.getBoundingClientRect().width : 0) + Math.min(name.scrollWidth, PROJECT_MOST);
        const head = (pic ? pic.getBoundingClientRect().width : 0) + (parseFloat(st.columnGap) || 0);
        crumb += head + Math.max(TITLE_LEAST, line);
        // Round 27 (D4): beside the running pill on a wide window the line keeps the project whole and the pill's words
        // give way first (r26-head.css reads this as the crumb's least).
        least = line ? Math.ceil(head + line + 2) : 0;
      } else if (c.classList.contains('crumb')) {
        // The crumb's fixed parts (the project, its chevron, the state's label) and a few letters of the title.
        const cg = parseFloat(st.columnGap) || 0;
        // The project's name: counted at its whole width (to its cap) while no pane is open, else it gives way.
        for (const p of c.children) {
          if (p.tagName === 'B' && p.classList.contains('ell')) continue;
          crumb += (p.classList.contains('cp') ? (lit ? 0 : Math.min(p.scrollWidth, PROJECT_MOST)) : p.getBoundingClientRect().width) + cg;
        }
        crumb += TITLE_LEAST;
      } else {
        // The running pill at its whole width: it gives way only after the keys have folded (styles/r14-thread.css).
        const words = c.classList.contains('wpl') ? c.querySelector<HTMLElement>('.ww') : null;
        room -= c.getBoundingClientRect().width + (words ? Math.max(0, words.scrollWidth - words.clientWidth) : 0);
      }
    }
    const need = n * KEY + (n - 1) * STEP + GROUP + (bar.querySelector('.pjrun') ? DIVIDER : 0);
    const left = room - gap * parts - need - crumb;
    const fold = left < 0;
    // The open pane's name, read whole even while it is dropped (its box is then 0 wide, its words still laid out).
    // Round 27 (item 83): every key with a name keeps it, folded to nothing while its pane is shut, so it can slide out.
    const name = el.querySelector<HTMLElement>('.on > .tkn');
    const bare = !fold && !!name && left - name.scrollWidth - NAME_PAD < 0;
    const was = bar.style.getPropertyValue('--c26-least');
    if (least && was !== `${least}px`) bar.style.setProperty('--c26-least', `${least}px`);
    else if (!least && was) bar.style.removeProperty('--c26-least');
    if (toolFold[id] !== fold) toolFold[id] = fold;
    if (toolBare[id] !== bare) toolBare[id] = bare;
  }
  // The title and the pill change what the bar holds without changing its size: measured again after they draw.
  $effect(() => {
    const sh = app.shells.get(id);
    void sh?.title;
    void sh?.run;
    // Round 26: the project's name is counted in the two-line head, so a new name is measured too.
    void app.project(sh?.projectId)?.name;
    if (el) void tick().then(() => requestAnimationFrame(() => measure()));
  });
  $effect(() => {
    void n;
    void lit;
    // The id as it is now: the cleanup runs as the thread goes, when its pane's id may read a thread that is gone.
    const me = id;
    const bar = el?.parentElement;
    if (!bar) return;
    const ro = new ResizeObserver(() => measure());
    ro.observe(bar);
    // What comes and goes beside the keys (the pill, loaded when an agent first works; the Run key; a chip) and what
    // changes its size: measured again then, never per frame.
    const watch = () => {
      for (const c of bar.children) if (c !== el) ro.observe(c);
    };
    watch();
    const mo = new MutationObserver(() => {
      watch();
      measure();
    });
    mo.observe(bar, { childList: true });
    return () => {
      mo.disconnect();
      ro.disconnect();
      delete toolFold[me];
      delete toolBare[me];
    };
  });
</script>

{#if n}
  <span class="tkeys tk26" class:folded={toolFold[id]} class:bare={toolBare[id]} data-folded={toolFold[id] ? "" : undefined} bind:this={el} role="group" aria-label={WB.tools}>
    {#each tools as t (t.id)}
      <button class="ib k" class:on={t.on} class:named={t.on && !!t.name} class:nm27={!!t.name} aria-pressed={t.on} aria-label={t.label} data-tip={t.tip} data-tool={t.id} onclick={t.act}><Icon name={t.icon} />{#if t.name}<span class="tkn" aria-hidden="true">{t.name}</span>{/if}{#if t.count}<b class="tkc num" aria-hidden="true">{cap(t.count)}</b>{/if}</button>
    {/each}
  </span>
{/if}
