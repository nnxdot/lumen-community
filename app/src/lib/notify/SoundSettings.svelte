<script lang="ts">
  import Icon from '../ui/Icon.svelte';
  import { cues, type Cue } from './sound-kit';
  import { configureSounds, previewSound, sounds } from './sounds.svelte';

  const prefs = $derived(sounds.prefs);
  let error = $state(false);
  function toggle(id: Cue) {
    const muted = prefs.muted;
    configureSounds({ muted: muted.includes(id) ? muted.filter(m => m !== id) : [...muted, id] });
  }
</script>

<h4 class="hd">Sounds</h4>
<div class="card desk-sounds">
  <button class="fl sw k" role="switch" aria-checked={prefs.enabled} onclick={() => configureSounds({ enabled: !prefs.enabled })}>
    <span class="bx" class:on={prefs.enabled}>{#if prefs.enabled}<Icon name="check" size={10} />{/if}</span>
    <span class="swt"><b>Play sounds on this device</b><span>Only while Lumen has focus. Pause and quiet hours silence automatic sounds.</span></span>
  </button>
  {#if prefs.enabled}
    <label class="volume"><span>Volume</span>
      <input type="range" min="0" max="100" value={prefs.volume} oninput={e => configureSounds({ volume: e.currentTarget.valueAsNumber })} />
      <span class="num">{prefs.volume}%</span>
    </label>
    {#each cues as sound (sound.id)}
      {@const on = !prefs.muted.includes(sound.id)}
      <div class="cue">
        <button class="fl sw k" role="switch" aria-checked={on} onclick={() => toggle(sound.id)}>
          <span class="bx" class:on>{#if on}<Icon name="check" size={10} />{/if}</span>
          <span class="swt"><b>{sound.name}</b><span>{sound.when}</span></span>
        </button>
        <button class="hear k" aria-label={'Preview ' + sound.name + ' · ' + sound.object} disabled={!prefs.volume}
          onclick={async () => { error = !(await previewSound(sound.id)); }}>
          <Icon name="play" size={14} /><span>{sound.object}</span>
        </button>
      </div>
    {/each}
    {#if error}<p class="snote" role="status">Audio is unavailable. Try playing the sound again.</p>{/if}
  {/if}
</div>

<style>
  .volume, .cue { display: flex; align-items: center; gap: 10px; border-top: 1px solid var(--rule); }
  .volume { padding: 12px; font-size: 13px; color: var(--tx); }
  .volume input { flex: 1; min-width: 0; accent-color: var(--color-acc); }
  .volume .num { min-width: 4ch; text-align: right; }
  .cue { gap: 0; }
  .desk-sounds .cue .sw { border-top: 0; min-width: 0; flex: 1; }
  .hear { margin-right: 10px; padding: 7px 10px; min-height: 36px; display: flex; align-items: center; justify-content: center; gap: 6px;
    width: min(123px, 36%); color: var(--tx); border: 1px solid var(--rule); border-radius: var(--radius-pill); font-size: 12px; overflow-wrap: anywhere; }
  .hear:hover { background: color-mix(in srgb, var(--color-acc) 10%, transparent); }
  .hear:disabled { opacity: 0.5; }
  @media (pointer: coarse) { .hear { min-height: 44px; } }
</style>
