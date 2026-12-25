<script lang="ts">
  // One thread in Side by Side (SHELL-11, PANELS-50): the whole thread's screen (the conversation, its own message box,
  // its panes) on an App of its own (columns.ts).
  // Round 13 (Sam's 17): a pane that throws while it draws, or whose thread never comes from the engine, shows
  // PaneFailed in its own place; the other panes and the rest of the app go on.
  // Round 28 (item 108, way B): the column has no head; its tab in the window's bar is its head (SplitTab.svelte), and
  // its menu reaches this column's App through `cols`. Pressing or typing in the column chooses it (its tab lights). It
  // comes in and goes with motion (side-motion.ts), and sits where its tab is by CSS `order`. What a column asks of
  // the window, it asks of the window: a Repository page, Settings, a thread's usage, another thread (a fork) go to the
  // window's own App, which draws them, and the column stays on its thread.
  import { onDestroy, untrack } from 'svelte';
  import { useApp, provideApp } from '../../state/context';
  import { ReviewPane, ThreadPane } from '../../state/lazy.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { columnApp, endColumn } from './columns';
  import { MOST, markColumn, split } from './split.svelte';
  import { cols, markSideCol } from './split-cols.svelte';
  import { colIn, colOut } from './side-motion';
  import { WSD } from './words-side';
  import PaneFailed, { noteFailed } from './PaneFailed.svelte';
  import { paneLate } from './pane-late.svelte';

  let { id, order = 0, ring = false, onAlone, onOut }: { id: string; order?: number; ring?: boolean; onAlone: () => void; onOut: () => void } = $props();
  const win = useApp();
  // svelte-ignore state_referenced_locally
  const col = columnApp(win, id);
  provideApp(col);
  markColumn();
  markSideCol();
  // svelte-ignore state_referenced_locally
  cols.apps[id] = col;
  onDestroy(() => {
    if (cols.apps[id] === col) delete cols.apps[id];
    endColumn(col);
  });
  void ThreadPane.get();
  const gone = $derived(col.status === 'open' && !!col.info && !col.shells.has(id) && !win.shells.has(id));
  // svelte-ignore state_referenced_locally
  const late = paneLate(col, id);
  // Its place as it leaves: a column going out keeps where it was while it sinks.
  let at = $state(0);
  $effect(() => {
    if (order >= 0) at = order;
  });
  // Under 640 px a pane opened in the column (Files, Preview, a GitHub page, an add-on's) covers it; wider, it sits
  // beside the thread, which keeps 280 px (side.css).
  let w = $state(0);

  // What the column asks of the window. A Repository page (from a chip, a link or More) shows as the window's page,
  // as it does from one thread; coming back from it, Side by Side is as it was. A review asked for here (a ready
  // thread's Review key) shows in this column, as the detail shows it for one thread (Detail.svelte's `what`).
  $effect(() => {
    const view = col.view;
    if (view === 'thread' || view === 'item') return;
    untrack(() => {
      if (view === 'git') {
        void Promise.all([import('../git/repo.svelte'), import('../git/links')]).then(([{ repoOf }, { openGit }]) => {
          const r = repoOf(col);
          if (r.projectId) void openGit(win, r.projectId, { threadId: r.threadId ?? undefined, tab: r.tab, item: r.item, watch: r.askWatch });
        });
      }
      col.view = 'thread';
    });
  });
  const kind = $derived(col.decisionKind(id));
  const review = $derived(col.view === 'item' && kind === 'review' && !col.shells.get(id)?.done && col.readyOpens(id) !== 'thread');
  $effect(() => {
    if (review) void ReviewPane.get();
  });
  $effect(() => {
    const tab = col.settingsTab;
    if (!tab) return;
    untrack(() => {
      win.settingsTab = tab;
      col.settingsTab = null;
    });
  });
  $effect(() => {
    const u = col.spend.usageOf;
    if (!u) return;
    untrack(() => {
      win.spend.usageOf = u;
      col.spend.usageOf = null;
    });
  });
  // Another thread opened from this column (a fork, a link to a thread): it comes in beside the others while there is
  // room, else it shows alone. This column stays on its own thread.
  $effect(() => {
    const sel = col.sel;
    if (sel === id) return;
    untrack(() => {
      // Its own thread not there (gone, or not come yet): the column stays on it, and nothing is opened.
      const ours = col.shells.has(id);
      col.sel = id;
      if (!sel || !ours || !col.shells.has(sel)) return;
      col.view = 'thread';
      if (split.ids.includes(sel)) split.on = sel;
      else if (split.ids.length < MOST) split.ids = [...split.ids, sel];
      else {
        split.ids = [];
        win.openThread(sel);
      }
    });
  });
  const choose = () => {
    if (split.on !== id) split.on = id;
  };
</script>

<section
  class="det sbc"
  class:narrow={w > 0 && w < 640}
  class:active={split.on === id}
  class:ring
  data-col={id}
  style:order={at}
  style:--sbcw="{w}px"
  bind:clientWidth={w}
  aria-label={col.shells.get(id)?.title || WSD.sideBySide}
  onpointerdowncapture={choose}
  onfocusin={choose}
  in:colIn
  out:colOut
>
  {#if gone}
    <div class="sbgone"><Icon name="circle-alert" size={16} /><span>{WSD.threadGone}</span><button class="btn out k" onclick={onOut}>{WSD.takeOut}</button></div>
  {:else if late.now}
    <PaneFailed onClose={onOut} onAlone={onAlone} />
  {:else if ThreadPane.c}
    <svelte:boundary onerror={noteFailed}>
      {#if review && ReviewPane.c}{#key id}<ReviewPane.c {id} />{/key}{:else}{#key id}<ThreadPane.c {id} />{/key}{/if}
      {#snippet failed()}<PaneFailed onClose={onOut} onAlone={onAlone} />{/snippet}
    </svelte:boundary>
  {/if}
</section>
