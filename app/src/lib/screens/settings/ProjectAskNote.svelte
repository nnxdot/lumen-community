<script lang="ts">
  // Round 16, lane projicon: a project's colour, picture, mark or look in the folder that waits or did not go through,
  // said in words (project-ask.svelte.ts), on its card beside the mark and at the top of its popover; Try again where
  // trying again can help, and a dismiss key. Nothing is drawn while nothing waits or failed.
  import Icon from '../../ui/Icon.svelte';
  import type { AskState } from './project-ask.svelte';
  import { WPA } from './words-project-ask';
  import './project-ask.css';

  let { ask, name, id, again, dismiss, where }: { ask: AskState | undefined; name: string; id?: string; again: () => void; dismiss: () => void; where: 'card' | 'pop' } = $props();
</script>

{#if ask && ask.state !== 'sending'}
  <div class="pjask {where === 'pop' ? 'in-pop' : 'on-card'}" class:bad={ask.state === 'failed'} {id} role={ask.state === 'failed' ? 'alert' : 'status'}>
    <span class="pjat">{#if ask.state === 'failed'}<Icon name="circle-alert" size={13} />{/if}{ask.text}</span>
    {#if ask.state === 'failed'}
      {#if ask.again}<button class="btn out sm k pjagain" onclick={again}><Icon name="refresh-cw" size={13} />{WPA.tryAgain}</button>{/if}
      <button class="ib k pjx" aria-label={WPA.dismiss(name)} data-tip={WPA.dismiss(name)} onclick={dismiss}><Icon name="x" size={14} /></button>
    {/if}
  </div>
{/if}
