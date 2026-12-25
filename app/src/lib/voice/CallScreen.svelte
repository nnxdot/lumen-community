<script lang="ts">
  import Blot from '../ui/Blot.svelte';
  // A call with a bot, as drawn (bots-call.png 1 and 2): the head (make it small, the bot's name and "bot", how long
  // and which computer, ⋯), its face (rings round it while it speaks), what it does now, what it says written as it
  // is said (what is said in ink, what is still to come in grey), a request as a card answered with a tap, her own
  // words as she says them, and Mute, Speaker, Type and End. A phone's whole screen, a pop-up on a computer. Drag the
  // head down (or its chevron) and the call rides small above the tab bar while she keeps using the app.
  import { tick } from 'svelte';
  import type { Bot } from '../protocol/types';
  import { useApp } from '../state/context';
  import BotLabel from '../ui/BotLabel.svelte';
  import { openBots, openFromBots } from '../bots/open';
  import { pictureOf } from '../bots/picture';
  import { call } from './call.svelte';
  import { speakable } from './speech';
  import { voice } from './voice.svelte';
  import { clockOf, WV } from './words-voice';
  import { W } from '../words';
  import ApprovalActions from '../screens/thread/ApprovalActions.svelte';
  import VIcon from './VIcon.svelte';
  import Level from './Level.svelte';

  let { bot, page }: { bot: Bot; page?: { left: number; width: number } } = $props();
  const app = useApp();
  const canShare = typeof navigator !== 'undefined' && !!navigator.mediaDevices?.getDisplayMedia && app.has('attachments');

  const touch = $derived(app.layout !== 'computer');
  const machine = $derived(app.machines.find((m) => m.self)?.name);
  const sub = $derived([clockOf(call.seconds), machine ? WV.onComputer(machine) : ''].filter(Boolean).join(' · '));
  let pic = $state<string | null>(null);
  $effect(() => {
    const p = bot.face.picture;
    pic = null;
    if (p) void pictureOf(app, p).then((u) => (pic = u));
  });

  // What it says, split where the voice is.
  const reply = $derived(call.reply ? speakable(call.reply.text) : '');
  const said = $derived(reply.slice(0, call.said));
  const toCome = $derived(reply.slice(call.said));
  const speaking = $derived(call.phase === 'speaking');
  const status = $derived(call.phase === 'starting' ? WV.connecting : call.muted ? WV.muted : speaking ? WV.speaking(bot.name) : call.phase === 'thinking' ? WV.thinking(bot.name) : WV.listening);
  const acknowledgement = $derived(call.phase==='thinking' && call.mine && !reply && !call.error);
  const heardSoFar = $derived(call.settled.join(' '));

  // A request waiting: the bot's own, or one in a thread its answer spoke of. Answered with a tap, never by voice.
  const ask = $derived.by(() => {
    const v = call.view;
    const own = v?.pending[0];
    if (own?.type === 'request') return { id: own.id, title: bot.name, who: WV.asksToRun(bot.name), what: own.command ?? own.path ?? own.url ?? own.title ?? '', whole: true, thread: null as string | null };
    const parts = call.reply && v?.entries.find((e) => e.type === 'notice' && e.bot?.kind === 'parts' && e.bot.entryId === call.reply?.id);
    const ids = parts && parts.type === 'notice' ? (parts.bot?.threads ?? []) : [];
    for (const tid of ids) {
      const s = app.shells.get(tid);
      if (s?.attention.kind !== 'request' || !s.attention.pendingId) continue;
      const what = s.attention.detail ?? '';
      return { id: s.attention.pendingId, title: s.title || W.untitled, who: WV.asksToRun(app.agentName(s.agentId)), what, whole: what.length < 2000, thread: tid };
    }
    return null;
  });
  let answering = $state(false);
  // A request that comes up is scrolled into view, its keys with it.
  let card: HTMLDivElement | undefined = $state();
  $effect(() => {
    if (ask?.id && card) card.scrollIntoView({ block: 'end', behavior: 'instant' });
  });
  async function answer(decision: 'allow' | 'deny') {
    if (!ask || answering) return;
    answering = true;
    try {
      await app.engine.pendingAnswer(decision === 'allow' ? { id: ask.id, decision, scope: 'once' } : { id: ask.id, decision });
    } catch (e) {
      app.fail(e);
    } finally {
      answering = false;
    }
  }
  function openThread(id: string) {
    call.small = true;
    openFromBots(app, id);
  }

  // Type: the keyboard without hanging up; what she types is said in the call.
  let typed = $state('');
  let field: HTMLInputElement | undefined = $state();
  async function type() {
    call.typing = !call.typing;
    if (call.typing) {
      await tick();
      field?.focus();
    }
  }
  function sendTyped() {
    const t = typed.trim();
    if (!t) return;
    if (call.view?.pending.length) {
      call.error = WV.callWaiting;
      return;
    }
    typed = '';
    void call.send(t);
  }

  // ⋯: open the chat, and the bot's voice on this device.
  let more = $state(false);
  const voices = $derived(voice.caps?.speak.ok ? voice.caps.speak.voices : []);
  const chosen = $derived(voice.prefs.bots[bot.id] ?? '');
  function openChat() {
    more = false;
    call.small = true;
    openBots(app, bot.id, 'chat');
  }

  // Dragged down by its head: it follows the finger and, past a third of the way or flung, it goes small.
  let dy = $state(0);
  let drag: { y: number; t: number; id: number } | null = null;
  function down(e: PointerEvent) {
    if (!touch || (e.target as HTMLElement).closest('button')) return;
    drag = { y: e.clientY, t: performance.now(), id: e.pointerId };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    dy = Math.max(0, e.clientY - drag.y);
  }
  function up(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    const v = dy / Math.max(1, performance.now() - drag.t);
    drag = null;
    if (dy > window.innerHeight / 3 || (dy > 40 && v > 0.6)) call.small = true;
    dy = 0;
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      if (more) more = false;
      else call.small = true;
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="vcall" class:touch class:fold={!!page} class:asking={!!ask} class:dragging={dy > 0} style:transform={dy ? `translateY(${dy}px)` : null} style:--vleft={page ? `${page.left}px` : null} style:--vwidth={page ? `${page.width}px` : null} role="dialog" aria-modal={!touch ? 'true' : undefined} aria-label={WV.call(bot.name)} tabindex="-1" onkeydown={onKey}>
  <div class="vtop" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} role="presentation">
    <button class="vround k" aria-label={WV.small} data-tip={WV.small} onclick={() => (call.small = true)}><VIcon name="chevron-down" size={19} /></button>
    <span class="vwho">
      <span class="vname" title={bot.name}><b class="bidi">{bot.name}</b><BotLabel /></span>
      <span class="vsub num">{sub}</span>
    </span>
    <button class="vround k" aria-label={WV.voice} aria-expanded={more} data-tip={WV.voice} onclick={() => (more = !more)}><VIcon name="ellipsis" size={19} /></button>
  </div>

  {#if call.screen}
    <button class="btn out k" style="margin:auto;flex-shrink:0;white-space:normal" onclick={()=>call.stopSharing()}>Sharing a frame per message · Stop</button>
  {/if}
  <div class="vmid">
    <div class="vface" class:speaking>
      <span class="vring r2" aria-hidden="true"></span>
      <span class="vring r1" aria-hidden="true"></span>
      {#if pic}<img class="vpic" src={pic} alt="" />{:else}<span class="vpic" aria-hidden="true"><Blot color={bot.face.color} blot={bot.face.blot} mark={bot.face.initials} animate/></span>{/if}
    </div>
    <p class="vstate" class:speak={speaking} class:mute={call.muted} role="status" aria-live="polite">
      <VIcon name={call.muted ? 'mic-off' : speaking ? 'volume-2' : 'mic'} size={16} /><span>{status}</span>
    </p>
    {#if !call.muted && (call.phase === 'listening' || call.phase === 'starting')}<Level n={call.level} tall />{/if}
    {#if acknowledgement}<p class="vhint">Heard you · Waiting for {bot.name}</p>{/if}
    {#if call.error}<p class="verr">{call.error}</p>{/if}

    {#if reply && (speaking || call.phase === 'thinking' || !call.heard)}
      <div class="vsaid" class:past={!speaking && call.phase !== 'thinking'}>
        <span class="vlab">{bot.name}</span>
        <p class="vwords bidi"><span>{said}</span><span class="tocome">{toCome}</span></p>
      </div>
    {/if}
    {#if !call.speaker && call.reply}<p class="vnote">{WV.noSpeaker(bot.name)}</p>{/if}

    {#if call.view?.pending[0]?.type === 'question'}
      <div class="vask">
        <p class="vnote">{call.view.pending[0].text}</p>
        <div class="vkeys2"><button class="btn out k" onclick={openChat}>{WV.openChat}</button></div>
      </div>
    {:else if ask}
      <div class="vask" bind:this={card}>
        <div class="vah"><span class="vai"><VIcon name="shield-alert" size={16} /></span><span class="vat"><b class="ell bidi">{ask.title}</b><span class="ell">{ask.who}</span></span></div>
        {#if ask.whole}
          <div class="vcmd"><code class="wrap">{ask.what}</code></div>
          <ApprovalActions surface="call" busy={answering} decide={answer} />
        {:else}
          <p class="vnote">{WV.tooLongHere}</p>
          {#if ask.thread}<div class="vkeys2"><button class="btn out k" onclick={() => openThread(ask.thread!)}>{WV.openThread}</button></div>{/if}
        {/if}
      </div>
    {/if}
  </div>

  <div class="vyou" class:hidden={speaking || (!!ask && !call.heard)}>
    {#if call.phase === 'thinking' && call.mine}
      <span class="vlab">{WV.you}</span>
      <p class="vwords mine bidi">{call.mine}</p>
    {:else if !speaking && call.heard}
      <span class="vlab">{WV.you}</span>
      <p class="vwords mine bidi"><span>{heardSoFar}</span>{#if call.live}<span class="tocome">{(heardSoFar ? ' ' : '') + call.live}</span>{/if}</p>
    {:else if call.phase === 'listening' && !call.muted && !reply}
      <p class="vhint">{call.screen?'Audio stays here. Each turn includes a picture of your shared screen.':WV.callPrivacy}</p>
    {/if}
  </div>

  {#if call.typing}
    <form class="vtype" onsubmit={(e) => (e.preventDefault(), sendTyped())}>
      <input bind:this={field} bind:value={typed} class="field" type="text" enterkeyhint="send" placeholder={WV.typeHere(bot.name)} aria-label={WV.typeHere(bot.name)} autocomplete="off" />
      <button class="send k" type="submit" aria-label={WV.send} aria-disabled={!typed.trim()}><VIcon name="arrow-up" size={touch ? 18 : 16} /></button>
    </form>
  {/if}

  <div class="vkeys" role="toolbar" aria-label={WV.call(bot.name)}>
    <span class="vk"><button class="vbig k" class:on={call.muted} aria-pressed={call.muted} aria-label={call.muted ? WV.unmute : WV.mute} onclick={() => call.toggleMute()}><VIcon name={call.muted ? 'mic-off' : 'mic'} size={22} /></button><span>{call.muted ? WV.unmute : WV.mute}</span></span>
    <span class="vk"><button class="vbig k" class:on={!call.speaker} aria-pressed={!call.speaker} aria-label={call.speaker ? WV.speaker : WV.speakerOff} aria-disabled={!voice.caps?.speak.ok} data-tip={voice.caps?.speak.ok ? undefined : WV.why('no-voices', voice.caps?.os ?? 'browser')} onclick={() => voice.caps?.speak.ok && call.toggleSpeaker()}><VIcon name={call.speaker ? 'volume-2' : 'volume-x'} size={22} /></button><span>{call.speaker ? WV.speaker : WV.speakerOff}</span></span>
    <span class="vk"><button class="vbig k" class:on={call.typing} aria-pressed={call.typing} aria-label={WV.type} onclick={type}><VIcon name="keyboard" size={22} /></button><span>{WV.type}</span></span>
    <span class="vk"><button class="vbig end k" aria-label={WV.endCall} data-tip={WV.endCall} onclick={() => void call.end()}><VIcon name="hangup" size={24} /></button><span>{WV.end}</span></span>
  </div>

  {#if more}
    <button class="vscrim" aria-label={WV.small} tabindex="-1" onclick={() => (more = false)}></button>
    <div class="vmore" role="menu" aria-label={WV.voice}>
      <button class="vmi k" role="menuitem" onclick={openChat}><VIcon name="message-square" size={16} />{WV.openChat}</button>
      {#if canShare}
        <button class="vmi k" role="menuitem" style="white-space:normal;height:auto;padding-block:10px" onclick={()=>{more=false;if(call.screen)call.stopSharing();else void call.share()}}>{call.screen?'Stop sharing':'Share screen · Save a frame in chat with each message'}</button>
      {/if}
      {#if voices.length}
        <div class="vmh">{WV.botVoice}</div>
        <div class="vml">
          <button class="vmi k" role="menuitemradio" aria-checked={!chosen} onclick={() => voice.setBotVoice(bot.id, null)}><span class="vtick">{#if !chosen}<VIcon name="check" size={14} />{/if}</span>{WV.systemVoice}</button>
          {#each voices as v (v.id)}
            <button class="vmi k" role="menuitemradio" aria-checked={chosen === v.id} onclick={() => voice.setBotVoice(bot.id, v.id)}><span class="vtick">{#if chosen === v.id}<VIcon name="check" size={14} />{/if}</span><span class="ell">{v.name}</span><span class="vlang">{v.lang}</span></button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>
