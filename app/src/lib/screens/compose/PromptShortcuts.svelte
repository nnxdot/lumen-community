<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { WW } from '../../words-work';

  let { onPrompt, onManage }: { onPrompt: (text: string) => void; onManage: () => void } = $props();
  const app = useApp();
  const prompts = $derived(app.prompts ?? []);
  const limit = 5;
</script>

<div class="mh">{WW.prompts}</div>
{#each prompts.slice(0, limit) as p (p.id)}
  <DropdownMenu.Item class="pi" onSelect={() => onPrompt(p.text)}>
    <Icon name={p.favorite ? 'star' : 'message-square-text'} /><span class="ell">{p.name}</span>
  </DropdownMenu.Item>
{/each}
<DropdownMenu.Item class="pi" onSelect={onManage}>
  <Icon name={prompts.length > limit ? 'search' : 'settings'} />
  {#if prompts.length > limit}All saved prompts ({prompts.length})…{:else}{WW.managePrompts}…{/if}
</DropdownMenu.Item>
