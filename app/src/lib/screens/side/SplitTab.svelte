<script lang="ts">
  // Round 28 (item 108, way B: tabs in the bar; drawing r28-notes/28-side-by-side-bar.html): one column of Side by
  // Side as a tab in the window's bar. The agent's mark, the thread's title and a dot in its state's colour (the
  // working dot while its agent works); the chosen column's tab is lit, and it and a tab pointed at show the key that
  // takes it out. Pressing the tab chooses its column and opens its menu (TabMenu.svelte, in that column's App);
  // dragging it moves it along (SplitPane.svelte does the drag).
  import { untrack } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import { cometColour } from '../../ui/comet';
  import { STATE_TONE, STATE_WORDS, W, rowLabel } from '../../words';
  import TabMenu from './TabMenu.svelte';
  import { cols } from './split-cols.svelte';
  import { split } from './split.svelte';
  import { WSD } from './words-side';
  import { WS28 } from './words-r28-side';

  let {
    id,
    first,
    last,
    press,
    dragged,
    onAlone,
    onOut,
    onMove,
  }: { id: string; first: boolean; last: boolean; press: (e: PointerEvent, id: string) => void; dragged: () => boolean; onAlone: () => void; onOut: () => void; onMove: (by: number) => void } = $props();
  const win = useApp();
  const s = $derived(cols.apps[id]?.shells.get(id) ?? win.shells.get(id));
  const bot = $derived(win.isBot(s?.agentId));
  const working = $derived(s?.run === 'working');
  const label = $derived.by(() => {
    if (!s || working) return null;
    return rowLabel(s.attention.kind, { detail: s.attention.detail, tool: s.attention.tool, addon: s.attention.addon, run: s.run, done: s.done, helpers: s.waitingOn?.agents });
  });
  const stateWord = $derived(working ? STATE_WORDS.working : (label?.word ?? ''));
  const tone = $derived(working ? 'work' : label ? STATE_TONE[label.kind] : '');
  const title = $derived(s?.title || W.untitled);
  const on = $derived(split.on === id);
  let open = $state(false);
  let el: HTMLButtonElement | undefined = $state();
  /** When the menu last closed: a press on the tab that closed it (outside the menu) does not open it again. */
  let shutAt = 0;
  function click() {
    if (dragged()) return;
    split.on = id;
    if (performance.now() - shutAt < 250) return;
    open = !open;
  }
  $effect(() => {
    const o = open;
    untrack(() => {
      if (o) cols.menu = id;
      else if (cols.menu === id) cols.menu = null;
    });
  });
</script>

<button
  bind:this={el}
  class="k sbtab"
  class:on
  class:open
  data-tab={id}
  aria-current={on ? 'true' : undefined}
  aria-haspopup="menu"
  aria-expanded={open}
  aria-label={WS28.tab(title, stateWord)}
  data-tip={open ? undefined : `${title}|${WS28.tabTip}`}
  onpointerdown={(e) => press(e, id)}
  onclick={click}
  onkeydown={(e) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      split.on = id;
      open = true;
    }
  }}
>
  <AgentPic agentId={s?.agentId} size={16} />
  <span class="ell bidi sbtt" class:unt={!s?.title}>{title}</span>
  {#if tone === 'work'}<i class="wdot sbtd" style:--cm={cometColour(s?.agentId, bot)} aria-hidden="true"></i>{:else if tone}<i class="sbtd {tone}" aria-hidden="true"></i>{/if}
</button>
<button class="ib k sbtx" aria-label={WSD.takeOut} data-tip={WSD.takeOut} onclick={onOut} tabindex={on ? 0 : -1}><Icon name="x" size={12} /></button>
{#if cols.apps[id]}
  {#key cols.apps[id]}
    <TabMenu col={cols.apps[id]} {id} anchor={el} bind:open {first} {last} {onAlone} {onOut} {onMove} onShut={() => (shutAt = performance.now())} />
  {/key}
{/if}
