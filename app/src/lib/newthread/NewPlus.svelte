<script lang="ts">
  // New thread's + key (round 9, polish10-computer p1): what the thread's + key holds, in New thread's own box: Attach,
  // the saved prompts with Manage, and Files (an "@" at the caret, which lists the project's files and threads).
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import PromptShortcuts from '../screens/compose/PromptShortcuts.svelte';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import { W } from '../words';
  import { WC } from '../words-compose';
  import { WW } from '../words-work';
  import { WN } from '../words-newthread';

  let { canAttach, canPrompts, files, onAttach, onCamera, onPrompt, onManage, onFiles, onTools }: { canAttach: boolean; canPrompts: boolean; files: boolean; onAttach: () => void; onCamera?: () => void; onPrompt: (text: string) => void; onManage: () => void; onFiles: () => void; onTools?: () => void } = $props();
  const app = useApp();
</script>

{#if canAttach || canPrompts || files || onTools}
  <Menu label={WN.more} tip={WN.more} cls="ib catt k" align="start">
    {#snippet button()}<Icon name="plus" />{/snippet}
    {#if canAttach}
      <DropdownMenu.Item class="pi" onSelect={onAttach}><Icon name="paperclip" />{WW.attach}…</DropdownMenu.Item>
      {#if onCamera}
        <DropdownMenu.Item class="pi" onSelect={onCamera}><Icon name="camera" />{WW.takePhoto}…</DropdownMenu.Item>
      {/if}
      <div class="mh">{WW.limits}</div>
    {/if}
    {#if files}
      <DropdownMenu.Item class="pi" onSelect={onFiles}><span class="nat" aria-hidden="true">@</span>{WC.files}<span class="sp"></span><span class="mq">{WC.filesTip}</span></DropdownMenu.Item>
    {/if}
    {#if canPrompts}
      {#if canAttach || files}<DropdownMenu.Separator class="sepr" />{/if}
      <PromptShortcuts {onPrompt} {onManage} />
    {/if}
    {#if onTools}<DropdownMenu.Item class="pi" onSelect={onTools}><Icon name="settings" />Composer &amp; prompt links…</DropdownMenu.Item>{/if}
  </Menu>
{:else}
  <button class="ib catt k" aria-label={W.attach} aria-disabled="true" data-tip={W.attachLater} onclick={() => app.warn(W.attachLater)}><Icon name="plus" /></button>
{/if}
