<script lang="ts">
  // Round 27 (lane lists, Sam's 74; drawing r27-notes/7-grouping.html, approved as drawn): the Group key in the list's
  // filter row on a computer, beside the project chip. Its menu: the six ways to group, then the two switches (helpers
  // under their thread, the most waiting first), each the menu's own tick. The Inbox and Threads keep their own choice.
  import { DropdownMenu } from 'bits-ui';
  import Menu from '../ui/Menu.svelte';
  import Icon from '../ui/Icon.svelte';
  import { WR27L } from '../words-r27-lists';
  import { grouping, setGrouping, type GPlace } from './grouping.svelte';
  import { BY_ICON, type GroupBy } from './grouping';
  import { herOrder, setHerOrder } from './order.svelte';
  import { useApp } from '../state/context';
  import './grouping.css';

  let { place, short = false }: { place: GPlace; short?: boolean } = $props();
  const app = useApp();
  const c = $derived(grouping[place]);
  // Round 27 (Sam's 96): once she has dragged a thread, the way back to the usual order.
  const hers = $derived(!!herOrder(app, place));
  const word = $derived(WR27L.by[c.by]);
</script>

<Menu label={WR27L.groupIs(word)} tip={short ? WR27L.groupIs(word) : WR27L.groupBy} cls="k r27gk{short ? ' r27short' : ''}" align="start">
  {#snippet button()}<Icon name="layers" size={14} /><span class="r27w">{WR27L.group}:</span><b>{word}</b><Icon name="chevron-down" size={12} />{/snippet}
  <DropdownMenu.Group>
    <DropdownMenu.GroupHeading class="pgh">{WR27L.groupBy}</DropdownMenu.GroupHeading>
    <DropdownMenu.RadioGroup value={c.by} onValueChange={(v) => setGrouping(place, { by: v as GroupBy })} aria-label={WR27L.groupBy}>
      {#each BY_ICON as [v, icon] (v)}
        <DropdownMenu.RadioItem class="pi" value={v} data-by={v} closeOnSelect>
          {#snippet children({ checked })}<Icon name={icon} /><span class="ell">{WR27L.by[v]}</span><span class="sp"></span>{#if checked}<Icon name="check" size={15} class="tick" />{/if}{/snippet}
        </DropdownMenu.RadioItem>
      {/each}
    </DropdownMenu.RadioGroup>
  </DropdownMenu.Group>
  <DropdownMenu.Separator class="sepr" />
  <DropdownMenu.CheckboxItem class="pi" checked={c.helpers} data-sw="helpers" closeOnSelect={false} onCheckedChange={(v) => setGrouping(place, { helpers: v })}>
    <Icon name="git-fork" /><span class="ell">{WR27L.helpers}</span><span class="sp"></span>{#if c.helpers}<Icon name="check" size={15} class="tick" />{/if}
  </DropdownMenu.CheckboxItem>
  <DropdownMenu.CheckboxItem class="pi" checked={c.waiting} data-sw="waiting" closeOnSelect={false} onCheckedChange={(v) => setGrouping(place, { waiting: v })}>
    <Icon name="hourglass" /><span class="ell">{WR27L.waiting}</span><span class="sp"></span>{#if c.waiting}<Icon name="check" size={15} class="tick" />{/if}
  </DropdownMenu.CheckboxItem>
  {#if hers}
    <DropdownMenu.Separator class="sepr" />
    <DropdownMenu.Item class="pi" data-usual onSelect={() => void setHerOrder(app, place, null)}><Icon name="rotate-ccw" /><span class="ell">{WR27L.usual}</span></DropdownMenu.Item>
  {/if}
</Menu>
