<script lang="ts">
  // Round 29 (lane side, item 136): Side by Side's tabs on the open Fold, as the computer's window bar has them since
  // build 19 (SplitPane.svelte): across the top of the left page, one pill per thread in Side by Side (four at most)
  // with its agent's mark and title, sharing the row. The two on the pages are lit; tapping another puts it on the
  // right page. A page's own More takes its thread out (SideRows, as since round 13). + adds one (the short list, as under the computer's +) while two are shown and
  // fewer than four are in; the lit Side by Side key at the end closes it, as on the computer.
  import { Popover } from 'bits-ui';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import { W } from '../../words';
  import SplitAdd from './SplitAdd.svelte';
  import { MOST, split } from './split.svelte';
  import { WSD } from './words-side';
  import { WS28 } from './words-r28-side';

  const win = useApp();
  let adding = $state(false);
  const shown = $derived(split.ids.slice(0, 2));
  /** A thread not on a page goes to the right page; the left keeps its own. */
  function pick(id: string) {
    if (shown.includes(id)) return;
    const [left] = split.ids;
    split.ids = [left, id, ...split.ids.filter((x) => x !== left && x !== id)];
  }
</script>

<div class="fstabs" role="group" aria-label={WS28.tabs}>
  <div class="fsts">
    {#each split.ids as id (id)}
      {@const s = win.shells.get(id)}
      {@const on = shown.includes(id)}
      <div class="fstw" class:on>
        <button class="k fstab" aria-current={on ? 'true' : undefined} aria-label={s?.title || W.untitled} onclick={() => pick(id)}>
          <AgentPic agentId={s?.agentId} size={16} />
          <span class="ell bidi" class:unt={!s?.title}>{s?.title || W.untitled}</span>
        </button>
      </div>
    {/each}
  </div>
  {#if split.ids.length >= 2 && split.ids.length < MOST}
    <Popover.Root bind:open={adding}>
      <Popover.Trigger class="rb k fsplus" aria-label={WS28.add}><Icon name="plus" size={19} /></Popover.Trigger>
      <Popover.Portal>
        <Popover.Content class="pop sbpop" side="bottom" align="end" sideOffset={6} collisionPadding={8}>
          <SplitAdd pop onDone={() => (adding = false)} />
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  {/if}
  <button class="rb k on fsleave" aria-pressed="true" aria-label={WSD.leave} onclick={() => (split.ids = [])}><Icon name="columns-2" size={19} /></button>
</div>
