<script lang="ts">
  // Round 26 (lane head, item 34; drawing r26-notes/1-notice-head.html, choice B): the key at the left of a thread's
  // head that hides and shows the thread list, 32 px, a bar key of the family. One icon in two states: the two-pane
  // glyph with its left pane filled while the list shows, and empty while it is hidden (r26-head.css). Its tip has
  // the shortcut. On a computer it is the list's key (screens/list-side.svelte.ts). Item 32: on the open Fold and a
  // tablet (`fold`) it is that device's own (phone/fold-list.svelte.ts), a key of the phone's bar, and not drawn in
  // book mode, where the two pages meet on the fold.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { listShown, toggleList, WLS } from '../list-side.svelte';
  import { foldList, toggleFoldList } from '../../phone/fold-list.svelte';
  import { posture } from '../../phone/posture.svelte';
  import { withMod } from '../../platform';
  import { WH26 } from '../../words-r26-head';
  import { inColumn } from '../side/split.svelte';

  let { fold = false }: { fold?: boolean } = $props();
  const app = useApp();
  const shown = $derived(fold ? !foldList.hidden : listShown());
  // R29 (136): not on a page of the Fold's Side by Side, where the list has given its page to a thread and the key
  // would do nothing.
  const column = inColumn();
  const word = $derived(fold ? (shown ? WH26.hideList : WH26.showList) : shown ? WLS.hide : WLS.show);
</script>

{#if !fold || (posture.kind !== 'book' && !column)}
  <button
    class="k lsk26 {fold ? 'rb' : 'ib lskey'}"
    class:on={shown}
    class:out={!shown}
    aria-label={word}
    aria-pressed={shown}
    data-tip={fold ? undefined : `${word}|${withMod(app.os, 'B')}`}
    onclick={() => (fold ? toggleFoldList() : toggleList(app))}><Icon name="panel-left" size={fold ? 19 : 18} /></button>
{/if}
