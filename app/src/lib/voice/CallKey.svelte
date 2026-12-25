<script lang="ts">
  // The call key in a bot's head (bots-call.png, 1: "A call key in the chat's head starts it"): where this device
  // hears on the device and the bot is on. A phone's round key, a computer's icon key. During a call with this bot it
  // takes her back to the call.
  import type { Bot } from '../protocol/types';
  import { useApp } from '../state/context';
  import { bots } from '../bots/bots.svelte';
  import { call } from './call.svelte';
  import { voice } from './voice.svelte';
  import { WV } from './words-voice';
  import VIcon from './VIcon.svelte';

  let { bot, round = false }: { bot: Bot; round?: boolean } = $props();
  const privacyId = $props.id();
  const app = useApp();
  const b = bots(app);
  $effect(() => {
    void voice.load();
  });
  const can = $derived(!app.guest && voice.caps?.listen.ok === true && bot.on && !b.paused && !voice.changing && voice.ears !== 'dictate');
  const here = $derived(call.bot === bot.id);
  const label = $derived(here ? WV.big(bot.name) : WV.call(bot.name));
</script>

{#if can}
  {#if !here}<span class="sr" id={privacyId}>{WV.callPrivacy}</span>{/if}
  <button class={round ? 'rb k vcallk' : 'ib k vcallk'} class:on={here} aria-label={label} aria-describedby={here ? undefined : privacyId} data-tip={here ? label : WV.callTip(bot.name)} onclick={() => void call.start(app, bot.id)}><VIcon name="phone" size={round ? 19 : 16} /></button>
{/if}
