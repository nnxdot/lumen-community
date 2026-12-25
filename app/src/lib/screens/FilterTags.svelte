<script lang="ts">
  // Round 9 (SHELL-07): the Threads list's filter by a tag, a group of the filter menu, loaded when the menu first
  // opens on an engine with tags. The tags in use, the most used first.
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { allTags } from '../filing/actions';
  import { WF } from '../words-filing';

  const app = useApp();
  const tags = $derived(allTags(app).slice(0, 12));
</script>

{#if tags.length}
  <DropdownMenu.Group>
    <DropdownMenu.GroupHeading class="pgh">{WF.tagsHead}</DropdownMenu.GroupHeading>
    {#each tags as t (t)}
      <DropdownMenu.Item class="pi" onSelect={() => app.setFilter({ tag: t })}><Icon name="hash" /><span class="ell bidi">{t}</span></DropdownMenu.Item>
    {/each}
  </DropdownMenu.Group>
{/if}
