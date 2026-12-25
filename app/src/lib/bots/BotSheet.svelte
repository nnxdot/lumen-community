<script lang="ts">
  // A phone's ⋯ on a bot's conversation, as a sheet (UI-RULES.md: a sheet, not a pop-up, on a phone): search its chats
  // and memory, a new conversation, its earlier ones, Activity and Settings, on or off. Dragged down to close.
  import type { Bot } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { leave, scrimIn, sheet as sheetAction } from '../phone/gesture';
  import { W } from '../words';
  import { bots } from './bots.svelte';
  import { WBU } from './words-botsui';

  let { bot, onclose, onsearch }: { bot: Bot; onclose: () => void; onsearch: () => void } = $props();
  const app = useApp();
  const b = bots(app);
  let scrim: HTMLElement | undefined = $state();
  function after(fn: () => unknown) {
    onclose();
    void fn();
  }
</script>

<button class="pscrim" bind:this={scrim} aria-label={W.cancel} tabindex="-1" onclick={onclose} in:scrimIn out:leave={{ kind: 'scrim' }}></button>
<div class="sheet" role="dialog" aria-modal="true" aria-label={bot.name} use:sheetAction={{ onClose: onclose, scrim: () => scrim }} out:leave={{ kind: 'sheet' }}>
  <span class="grab" aria-hidden="true"></span>
  <h5>{bot.name}</h5>
  <div class="sb">
    <button class="mrow k" onclick={() => after(onsearch)}><Icon name="search" size={15} />{WBU.searchOne(bot.name)}</button>
    <button class="mrow k" aria-disabled={bot.run === 'working'} onclick={() => bot.run !== 'working' && after(() => b.fresh(bot.id))}><Icon name="square-pen" size={15} />{WBU.newConversation}</button>
    {#each (bot.earlier ?? []).slice(0, 5) as t, i (t)}
      <button class="mrow k" onclick={() => after(() => b.openChat(t))}><Icon name="message-square-text" size={15} />{WBU.conversationN(i + 1)}</button>
    {/each}
    <button class="mrow k" onclick={() => after(() => b.open(bot.id, 'activity'))}><Icon name="list-checks" size={15} />{WBU.activity}</button>
    <button class="mrow k" onclick={() => after(() => b.open(bot.id, 'settings'))}><Icon name="sliders-horizontal" size={15} />{WBU.settings}</button>
    <button class="mrow k" onclick={() => after(() => b.put({ id: bot.id, on: !bot.on }))}><Icon name={bot.on ? 'circle-pause' : 'play'} size={15} />{bot.on ? WBU.turnOff : WBU.turnOn}</button>
  </div>
</div>
