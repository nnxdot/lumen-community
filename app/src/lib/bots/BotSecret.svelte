<script lang="ts">
  // A job asks the person for a secret (round 9, BOTS-39): a private field above the bot's message box. What is typed
  // goes to the bot's computer, saved in a file only the bot reads; it is never shown in the chat. Not now declines.
  import type { Bot, BotSecretAsk } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { bots } from './bots.svelte';
  import { WBU } from './words-botsui';

  let { bot, ask }: { bot: Bot; ask: BotSecretAsk } = $props();
  const app = useApp();
  const b = bots(app);
  let value = $state('');
  let busy = $state(false);
  async function give(v?: string) {
    if (busy) return;
    busy = true;
    if (await b.secret(bot.id, ask.id, v)) {
      value = '';
      if (v) app.say(WBU.secretSaved);
    }
    busy = false;
  }
</script>

<form class="bsec" aria-label={WBU.secretAsk(bot.name, ask)} onsubmit={(e) => (e.preventDefault(), value && void give(value))}>
  <div class="bsh2"><Icon name="shield" size={15} /><b class="wrap">{WBU.secretAsk(bot.name, ask)}</b></div>
  {#if ask.purpose}<p class="bsp bidi">{ask.purpose}</p>{/if}
  <div class="bsr">
    <input class="field" type="password" autocomplete="off" spellcheck="false" aria-label={WBU.secretField(ask)} placeholder={WBU.secretField(ask)} bind:value />
    <button type="button" class="btn out k" onclick={() => give()}>{WBU.secretNo}</button>
    <button type="submit" class="btn pri k" aria-disabled={!value || busy}>{WBU.secretSave}</button>
  </div>
  <p class="bsn">{WBU.secretNote}</p>
</form>
