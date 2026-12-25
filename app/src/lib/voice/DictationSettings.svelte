<script lang="ts">
  import { voice } from './voice.svelte';
  import { canHold, shortcuts } from './hold';
  import { recommend } from './phrases';
  import { WV, type Os } from './words-voice';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import { DropdownMenu } from 'bits-ui';
  import { live } from './slots.svelte';

  let { os, touch }: { os: Os; touch: boolean } = $props();
  const best = $derived(recommend(navigator.hardwareConcurrency || 2, (navigator as Navigator & { deviceMemory?: number }).deviceMemory, os === 'android'));
  const locked = $derived(!!voice.changing || !!voice.ears || voice.installing || live.call);
  const names = { tiny: 'Tiny', base: 'Base', small: 'Small' };
  const extras = [
    { key: 'fillers', title: 'Remove filler words', detail: 'Skip English hesitations like “um” and “uh”.' },
    { key: 'grammar', title: 'Clean up grammar', detail: 'A small English model trained on built-in examples checks verb agreement. Lumen also capitalizes sentences. Your words stay out of training.' },
  ] as const;

  function system() {
    voice.set({ model: undefined });
    voice.problem = '';
    void voice.again();
  }
</script>

<h4 class="hd vdhd">On-device speech</h4>
<div class="card vset" class:touch>
  <div class="fl vsr engine" class:chosen={!voice.prefs.model}>
    <div class="voice-icon"><Icon name="mic" size={19}/></div>
    <span class="swt"><b>System {voice.prefs.model ? '' : '· Selected'}</b>
      <span>Use your device’s built-in speech recognition.</span>
    </span>
    {#if voice.prefs.model}<button class="btn out k" disabled={locked} onclick={system}>Use system</button>{/if}
  </div>
  {#if voice.items.length}
    <div class="fl vsr engine" class:chosen={!!voice.prefs.model}>
      <div class="voice-icon"><svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M2 9v2m4-6v10m4-13v16m4-11v6m4-5v4"/></svg></div>
      <span class="swt">
        <b>Whisper {voice.prefs.model ? '· Selected' : ''}</b>
        <span>Dictate offline. Download once from Hugging Face or import a local model.</span>
      </span>
    </div>
    <details class="model-help">
      <summary>Model files and dictation tips</summary>
      <p>Import ggml-tiny.bin, ggml-base.bin or ggml-small.bin from ggerganov/whisper.cpp. Lumen verifies and selects the model. No account or API fees are required.</p>
      <p>Words appear as you speak. Pause for two seconds for a new paragraph or five to finish dictating.</p>
    </details>
    {#each voice.items as m (m.id)}
      {@const selected = voice.prefs.model === m.id && m.installed}
      <div class="fl vsr model" class:chosen={selected}>
        <span class="swt">
          <b>{names[m.id]}{selected ? ' · Selected' : ''}</b>
          <span>{Math.ceil(m.bytes / 1e6)} MB{m.id === best ? ' · Recommended for this device' : ''}{m.present && !m.installed ? ' · Needs repair' : ''}</span>
          {#if voice.changing === m.id}
            <span role="status">{voice.progress ? Math.floor(voice.progress / m.bytes * 100) + '% read' : 'Working…'}</span>
          {/if}
        </span>
        <div class="actions">
          {#if !selected}
            <button class="btn out k" disabled={locked} aria-label="{m.installed ? 'Use' : 'Install'} Whisper {names[m.id]}" onclick={() => voice.change(m.id, m.installed ? 'verify' : 'install')}>{m.installed ? 'Use' : 'Install'}</button>
          {/if}
          <button class="lk k" disabled={locked} aria-label="Import and use ggml-{m.id}.bin" onclick={() => voice.change(m.id, 'import')}>Import</button>
          {#if m.present}
            {#if m.installed}
              <button class="lk k" disabled={locked} aria-label="Update and use Whisper {names[m.id]}" onclick={() => voice.change(m.id, 'install')}>Update</button>
            {/if}
            <button class="lk k" disabled={locked} aria-label="Delete Whisper {names[m.id]}" onclick={() => voice.change(m.id, 'delete')}>Delete</button>
          {/if}
        </div>
      </div>
    {/each}
  {:else}
    <div class="fl vsr"><span class="swt"><span>Whisper is unavailable on this device. It needs a supported processor and microphone capture in the native app.</span></span></div>
  {/if}
  {#if voice.problem}<div class="fl" role="alert">{voice.problem}</div>{/if}
</div>
<p class="voice-info">Audio stays on this device. Unsent dictation in existing threads stays in memory until you send it, clear it or close Lumen. {WV.callsOn}</p>
<h4 class="hd">Text cleanup</h4>
<div class="card vset" class:touch>
  {#each extras as option (option.key)}
    <button class="fl sw k" role="switch" aria-checked={!!voice.prefs[option.key]} onclick={() => voice.set({ [option.key]: !voice.prefs[option.key] })}>
      <span class="bx" class:on={voice.prefs[option.key]}>{#if voice.prefs[option.key]}<Icon name="check" size={10} />{/if}</span>
      <span class="swt"><b>{option.title}</b><span>{option.detail}</span></span>
    </button>
  {/each}
</div>
  {#if canHold(os)}
    <h4 class="hd">Keyboard</h4>
    <div class="card vset" class:touch>
    <div class="fl vsr">
      <span class="swt">
        <b>Global push to talk</b>
        <span>Hold to dictate into the focused composer in Lumen’s visible main window, even from another app. Release to stop. Each hold lasts up to one minute.</span>
        {#if voice.shortcutError}<span role="alert">Shortcut unavailable. Choose another combination.</span>{/if}
      </span>
      <Menu label="Global push to talk" cls="btn out k" align="end">
        {#snippet button()}{voice.prefs.shortcut || 'Off'}<Icon name="chevron-down" size={14} />{/snippet}
        {#each shortcuts as key (key)}
          <DropdownMenu.Item class="pi" onSelect={() => void voice.setShortcut(key)}>
            <span>{key || 'Off'}</span><span class="sp"></span>{#if (voice.prefs.shortcut || '') === key}<Icon name="check" />{/if}
          </DropdownMenu.Item>
        {/each}
      </Menu>
    </div>
    </div>
  {/if}

<style>
  .engine {gap:10px; padding-block:14px;}
  .voice-icon {display:grid;place-items:center;width:34px;height:34px;border-radius:var(--radius-10);background:var(--color-s1);flex:none}
  .chosen .voice-icon {color:var(--color-acc-tx); background:var(--color-acc-pale)}
  .chosen b { color:var(--color-acc-tx); }
  .model-help,.voice-info {font-size:12.5px; line-height:1.5; color:var(--color-m1); padding:10px 14px;}
  summary { cursor:pointer; color:var(--color-acc-tx); }
  .model-help p { margin-top:7px; }
  .model .swt {min-width:110px;flex:1}
  .model { gap:8px; }

  .model { align-items: center; flex-wrap: wrap; }
  .actions { display: flex; flex-wrap: wrap; gap: 12px; align-items: center; }
  .actions button { min-height: 32px; }
  .touch .actions button { min-height: 44px; }
</style>
