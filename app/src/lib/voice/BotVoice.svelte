<script lang="ts">
  // A bot's spoken voice (BOTS-24): how its answers sound in a call, on this device (each device has its own voices);
  // the system's own until she picks one. In the bot's Settings, in their own look, where this device can speak; kept
  // on this device as soon as it is picked (it is not one of the settings Save sends to the engine).
  import type { Bot } from '../protocol/types';
  import { voice } from './voice.svelte';
  import { WV } from './words-voice';
  import VIcon from './VIcon.svelte';
  import Pick from '../ui/Pick.svelte';

  // Round 24 (lane botset): `row`, one row inside the bot's "How it talks" box, with no heading, card or note.
  let { bot, row = false }: { bot?: Bot; row?: boolean } = $props();
  $effect(() => {
    void voice.load();
  });
  const voices = $derived(voice.caps?.speak.ok ? voice.caps.speak.voices : []);
  const chosen = $derived(bot && voice.prefs.bots[bot.id] && voices.some((v) => v.id === voice.prefs.bots[bot.id]) ? voice.prefs.bots[bot.id] : '');
</script>

{#if bot && voices.length && row}
  <div class="srow vbotvoice b24row bvoice">
    <label class="sl" for="bot-voice">{WV.botVoice}</label>
    <Pick id="bot-voice" label={WV.botVoice} pick="bot-voice" value={chosen} options={[{ value: '', label: WV.systemVoice }, ...voices.map((v) => ({ value: v.id, label: `${v.name} · ${v.lang}` }))]} onpick={(v) => voice.setBotVoice(bot.id, v || null)} />
    <button class="btn out sm k vhearbot" onclick={() => void voice.say(WV.sample(bot.name), { botId: bot.id })}><VIcon name="volume-2" size={14} />{WV.hear}</button>
  </div>
{:else if bot && voices.length}
  <h4 class="hd">{WV.voiceHead}</h4>
  <div class="card vbotvoice">
    <div class="srow">
      <label class="sl" for="bot-voice">{WV.botVoice}</label>
      <Pick id="bot-voice" label={WV.botVoice} pick="bot-voice" value={chosen} options={[{ value: '', label: WV.systemVoice }, ...voices.map((v) => ({ value: v.id, label: `${v.name} · ${v.lang}` }))]} onpick={(v) => voice.setBotVoice(bot.id, v || null)} />
      <button class="btn out k vhearbot" onclick={() => void voice.say(WV.sample(bot.name), { botId: bot.id })}><VIcon name="volume-2" size={15} />{WV.hear}</button>
    </div>
  </div>
  <p class="snote out">{WV.botVoiceHelp}</p>
{/if}
