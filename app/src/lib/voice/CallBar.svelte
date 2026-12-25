<script lang="ts">
  import Blot from '../ui/Blot.svelte';
  // The call made small (bots-call.png 3: "Swipe the call down and it rides above the tab bar"): its face, name and
  // time, that it listens (or speaks, or is muted), the mic and End. Pressed anywhere else, the call is big again.
  import type { Bot } from '../protocol/types';
  import { useApp } from '../state/context';
  import { pictureOf } from '../bots/picture';
  import { call } from './call.svelte';
  import { clockOf, WV } from './words-voice';
  import VIcon from './VIcon.svelte';
  import Level from './Level.svelte';

  /** place: where it floats; none: in the flow (the sidebar's foot on a computer). */
  let { bot, place }: { bot: Bot; place?: { left: number; bottom: number; width: number } } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  let pic = $state<string | null>(null);
  $effect(() => {
    const p = bot.face.picture;
    pic = null;
    if (p) void pictureOf(app, p).then((u) => (pic = u));
  });
  const speaking = $derived(call.phase === 'speaking');
  const what = $derived(call.muted ? WV.muted : speaking ? WV.speaking(bot.name) : call.phase === 'thinking' ? WV.thinking(bot.name) : WV.listening);
</script>

<div class="vcbar" class:touch class:inline={!place} style:left={place ? `${place.left}px` : null} style:bottom={place ? `${place.bottom}px` : null} style:width={place ? `${place.width}px` : null} role="region" aria-label={WV.call(bot.name)}>
  <button class="vbarmain k" aria-label={WV.big(bot.name)} onclick={() => (call.small = false)}>
    {#if pic}<img class="vbf" src={pic} alt="" />{:else}<span class="vbf" aria-hidden="true"><Blot color={bot.face.color} blot={bot.face.blot} mark={bot.face.initials} animate/></span>{/if}
    <span class="vbt">
      <span class="vbn"><b class="ell bidi">{bot.name}</b><span class="num">{clockOf(call.seconds)}</span></span>
      <span class="vbs" class:speak={speaking} class:mute={call.muted}>{#if !call.muted && !speaking}<Level n={call.level} bars={8} />{:else}<VIcon name={call.muted ? 'mic-off' : 'volume-2'} size={13} />{/if}<span class="ell">{what}</span></span>
    </span>
  </button>
  <button class="vbk k" class:on={call.muted} aria-pressed={call.muted} aria-label={call.muted ? WV.unmute : WV.mute} data-tip={call.muted ? WV.unmute : WV.mute} onclick={() => call.toggleMute()}><VIcon name={call.muted ? 'mic-off' : 'mic'} size={touch ? 19 : 16} /></button>
  <button class="vbk end k" aria-label={WV.endCall} data-tip={WV.endCall} onclick={() => void call.end()}><VIcon name="hangup" size={touch ? 20 : 17} /></button>
</div>
