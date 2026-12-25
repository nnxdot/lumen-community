<script lang="ts">
  // Settings, General, Voice (round 9, lane voice): what this device can do with speech, and why not where it cannot
  // (the keys are absent there); Download speech where the system offers on-device speech to download (only from this
  // key); Read replies aloud, the voice and its pace. This device's own: nothing of it reaches the engine.
  // Round 23 (lane shell, polish 7): the voice heard in place, a play key with its waveform, its name and Change, and
  // pace as a slider; "Try the voice" is gone (play is by the voice). Settings → Threads → Voice.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { live } from './slots.svelte';
  import { voice, type Pace } from './voice.svelte';
  import { WV } from './words-voice';
  import VIcon from './VIcon.svelte';
  import './voice-settings-r23.css';
  import DictationSettings from './DictationSettings.svelte';
  import DictionarySettings from './DictionarySettings.svelte';
  import Menu from '../ui/Menu.svelte';
  import { DropdownMenu } from 'bits-ui';
  import { WSH } from '../screens/settings/words-r23s-shell';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  $effect(() => {
    void voice.load();
  });
  const c = $derived(voice.caps);
  const locked = $derived(!!voice.changing || !!voice.ears || voice.installing || live.call);
  const installed = $derived(voice.items.filter(m => m.installed));
  const names = typeof Intl.DisplayNames === 'function' ? new Intl.DisplayNames(['en'], { type: 'language' }) : undefined;
  function languageName(id: string) {
    try { return names?.of(id) || id; } catch { return id; }
  }
  const languages = $derived(Array.from(new Set([
    ...navigator.languages, ...(voice.prefs.language ? [voice.prefs.language] : []),
    'ar-SA','zh-CN','zh-TW','cs-CZ','da-DK','nl-NL','en-US','en-GB','fr-FR','de-DE','el-GR','hi-IN','id-ID',
    'it-IT','ja-JP','ko-KR','pl-PL','pt-BR','pt-PT','ru-RU','es-ES','es-MX','sv-SE','tr-TR','uk-UA','vi-VN',
  ])).sort((a,b) => languageName(a).localeCompare(languageName(b))));
  const os = $derived(c?.os ?? 'browser');
  const voices = $derived(c?.speak.ok ? c.speak.voices : []);
  const chosen = $derived(voice.voiceFor() ?? '');
  const PACES: Pace[] = ['slow', 'usual', 'fast'];
  async function get() {
    const ok = await voice.install();
    if (!ok) app.warn(WV.failed);
  }
  // Round 23 (polish 7): the voice heard in place. Play speaks one sentence at the pace set; its waveform (the voice's
  // own, drawn from its name) lights as the words are said, and the key stops it.
  const shownVoice = $derived(voices.find((v) => v.id === chosen));
  const BARS = 15;
  const wave = $derived.by(() => {
    let h = 7;
    const seed = shownVoice?.id ?? 'system';
    for (const ch of seed) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
    return Array.from({ length: BARS }, (_, i) => {
      h = (h * 1103515245 + 12345) >>> 0;
      return 4 + ((h >>> 8) % 15) + (i % 3 === 1 ? 3 : 0);
    });
  });
  let playing = $state(false);
  let heard = $state(0);
  let stopper: { stop(): void } | null | undefined = null;
  async function hear() {
    if (playing) {
      stopper?.stop();
      playing = false;
      heard = 0;
      return;
    }
    const text = WSH.sample;
    playing = true;
    heard = 0;
    stopper = await voice.say(text, {
      word: (at) => (heard = Math.min(1, at / text.length)),
      end: () => {
        playing = false;
        heard = 0;
      },
    });
  }
  $effect(() => () => {
    if (playing) stopper?.stop();
  });
  // Pace as a slider of three stops; the arrows, Home and End move it, and a press on the track goes to the nearest.
  const paceAt = $derived(Math.max(0, PACES.indexOf(voice.prefs.pace)));
  function setPace(i: number) {
    const p = PACES[Math.max(0, Math.min(PACES.length - 1, i))];
    if (p !== voice.prefs.pace) voice.set({ pace: p });
  }
  function paceKeys(e: KeyboardEvent) {
    const to = e.key === 'ArrowRight' || e.key === 'ArrowUp' ? paceAt + 1 : e.key === 'ArrowLeft' || e.key === 'ArrowDown' ? paceAt - 1 : e.key === 'Home' ? 0 : e.key === 'End' ? PACES.length - 1 : null;
    if (to === null) return;
    e.preventDefault();
    setPace(to);
  }
  let track: HTMLElement | undefined = $state();
  let dragging = false;
  function paceFrom(e: PointerEvent) {
    const r = track?.getBoundingClientRect();
    if (!r || !r.width) return;
    setPace(Math.round(((e.clientX - r.left) / r.width) * (PACES.length - 1)));
  }
</script>

<h4 class="hd">{WSH.voice}</h4>
{#if c}
  <div class="card prefs-card voice-prefs">
    <div class="pref-select">
      Dictation
      <Menu label="Dictation" cls="pref-current k" disabled={locked || (!voice.prefs.model && !installed.length)}>
        {#snippet button()}
          <span class="ell">{voice.prefs.model ? 'Whisper · ' + voice.prefs.model : 'System'}</span>
          {#if installed.length || voice.prefs.model}<Icon name="chevron-down" size={14} />{/if}
        {/snippet}
        <DropdownMenu.Item class="pi" onSelect={() => {
          voice.set({model:undefined});
          voice.problem = '';
          void voice.again();
        }}>System<span class="sp"></span>{#if !voice.prefs.model}<Icon name="check" />{/if}</DropdownMenu.Item>
        {#if voice.prefs.model && !installed.some(m => m.id === voice.prefs.model)}
          <DropdownMenu.Item class="pi" disabled>Whisper · {voice.prefs.model} (unavailable)</DropdownMenu.Item>
        {/if}
        {#each installed as m (m.id)}
          <DropdownMenu.Item class="pi" onSelect={() => void voice.change(m.id, 'verify')}>
            Whisper · {m.id}<span class="sp"></span>{#if voice.prefs.model === m.id}<Icon name="check" />{/if}
          </DropdownMenu.Item>
        {/each}
      </Menu>
    </div>
    <div class="pref-select" data-find="Language">
      Language
      <Menu label="Language" cls="pref-current k" disabled={locked}>
        {#snippet button()}
          <span class="ell">{voice.prefs.language ? languageName(voice.prefs.language) : 'Automatic'}</span>
          <Icon name="chevron-down" size={14} />
        {/snippet}
        {#each ['', ...languages] as language (language)}
          <DropdownMenu.Item class="pi" onSelect={() => {
            voice.set({language:language || undefined});
            void voice.again();
          }}>
            <span class="ell">{language ? languageName(language) : 'Automatic'}</span><span class="sp"></span>
            {#if (voice.prefs.language ?? '') === language}<Icon name="check" />{/if}
          </DropdownMenu.Item>
        {/each}
      </Menu>
    </div>
  </div>
{/if}
<div class="card vset" class:touch>
  {#if !c}
    <div class="fl vsr"><span class="vsi"><VIcon name="mic" size={16} /></span><span class="swt"><b>{WV.dictationCalls}</b><span>…</span></span></div>
  {:else}
    <div class="fl vsr">
      <span class="vsi" class:ok={c.listen.ok}><VIcon name={c.listen.ok ? 'mic' : 'mic-off'} size={16} /></span>
      <span class="swt"><b>{WV.dictationCalls}</b><span>{voice.prefs.model && !c.listen.ok ? 'The selected Whisper model is unavailable. Reinstall it or select System below.' : c.listen.ok ? WV.dictationOn(os) + ' ' + WV.callsOn : c.listen.why === 'download' ? WV.getSpeechHelp(os) : WV.why(c.listen.why, os)}</span></span>
      {#if !c.listen.ok && c.listen.why === 'download'}
        <button class="btn out k vget" disabled={voice.installing} onclick={get}><Icon name="arrow-down" size={15} />{voice.installing ? WV.gettingSpeech : WV.getSpeech}</button>
      {/if}
    </div>
    {#if c.speak.ok}
      <button class="fl sw k vreadrow" role="switch" aria-checked={voice.prefs.read} onclick={() => voice.set({ read: !voice.prefs.read })}>
        <span class="bx" class:on={voice.prefs.read}>{#if voice.prefs.read}<Icon name="check" size={10} />{/if}</span>
        <span class="swt"><b>{WV.readReplies}</b><span>{WV.readRepliesHelp}</span></span>
      </button>
      <!-- Round 23 (polish 7): play with the voice's waveform, its name, Change (Lumen's own menu, round 18). -->
      <div class="srow vplay" data-find={WSH.voiceRow}>
        <button class="vpk k" class:on={playing} aria-label={playing ? WSH.stop : WSH.play} aria-pressed={playing} onclick={hear}><Icon name={playing ? 'square' : 'play'} size={14} /></button>
        <span class="vwave" aria-hidden="true">
          {#each wave as h, i (i)}<i class:lit={playing && i / BARS < heard + 0.02} style:height="{h}px"></i>{/each}
        </span>
        <span class="vnm">
          <b class="ell bidi">{shownVoice?.name ?? WSH.systemVoice}</b>
          <small class="ell">{shownVoice ? WSH.voiceOf(shownVoice.lang) : WSH.systemVoiceLine}</small>
        </span>
        <Menu label={WV.voice} cls="btn out k vchg" align="end">
          {#snippet button()}{WSH.change}<Icon name="chevron-down" size={14} />{/snippet}
          {#each [{ id: '', name: WSH.systemVoice, lang: '' }, ...voices] as v (v.id)}
            <DropdownMenu.Item class="pi{v.lang ? ' tall' : ''}" onSelect={() => voice.set({ voice: v.id || undefined })}>
              {#if v.lang}<span class="pi2"><b>{v.name}</b><small>{v.lang}</small></span>{:else}<span class="ell">{v.name}</span>{/if}<span class="sp"></span>{#if v.id === chosen}<Icon name="check" />{/if}
            </DropdownMenu.Item>
          {/each}
        </Menu>
      </div>
      <div class="srow vpacerow">
        <span class="sl" id="v-pace">{WV.pace}</span>
        <span class="vpace2">
          <span class="vpw" aria-hidden="true">{WSH.slower}</span>
          <span
            class="vtrack k"
            bind:this={track}
            role="slider"
            tabindex="0"
            aria-labelledby="v-pace"
            aria-valuemin={0}
            aria-valuemax={PACES.length - 1}
            aria-valuenow={paceAt}
            aria-valuetext={WV.paces[voice.prefs.pace]}
            onkeydown={paceKeys}
            onpointerdown={(e) => {
              dragging = true;
              (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
              paceFrom(e);
            }}
            onpointermove={(e) => dragging && paceFrom(e)}
            onpointerup={() => (dragging = false)}
            onpointercancel={() => (dragging = false)}
          >
            <span class="vfill" style:width="{(paceAt / (PACES.length - 1)) * 100}%"></span>
            {#each PACES as p, i (p)}<span class="vstop" class:past={i <= paceAt} style:left="{(i / (PACES.length - 1)) * 100}%"></span>{/each}
            <span class="vknob" style:left="{(paceAt / (PACES.length - 1)) * 100}%"></span>
          </span>
          <span class="vpw" aria-hidden="true">{WSH.faster}</span>
        </span>
      </div>
    {:else}
      <div class="fl vsr">
        <span class="vsi"><VIcon name="volume-x" size={16} /></span>
        <span class="swt"><b>{WV.readReplies}</b><span>{WV.why(c.speak.why, os)}</span></span>
      </div>
    {/if}
  {/if}
</div>
{#if c}<DictationSettings {os} {touch} />{/if}
<!-- r23-dictionary: her words for dictation, kept on the computer; shown wherever the engine keeps them. -->
{#if app.has('dictionary') && app.settings}<DictionarySettings />{/if}
