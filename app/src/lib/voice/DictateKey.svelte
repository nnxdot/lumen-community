<script lang="ts">
  // Dictation in a message box (THREAD-10, PLATFORM-20): a mic key where this device hears on the device, and none
  // where it cannot (Settings, General, Voice says why). Pressed, it listens (the system asks for the microphone the
  // first time) and her words go in at the caret as she speaks; it shows it is listening by its light. Press it
  // again to stop and keep the words, or Discard to put the box back as it was. Nothing is ever sent by itself, and
  // typing or sending takes the box back from it.
  import { useApp } from '../state/context';
  import { type Hearing } from './speech';
  import { joined, place } from './turns';
  import { dictation } from './dictionary/dictation';
  import { target } from './hold';
  import { live as session } from './slots.svelte';
  import { voice } from './voice.svelte';
  import { WV } from './words-voice';
  import VIcon from './VIcon.svelte';
  import Level from './Level.svelte';
  import { Veil } from './veil';
  import { scale, type TransitionConfig } from 'svelte/transition';
  import { cubicIn } from 'svelte/easing';

  let { field, active, disabled = false, size = 'pc' }: { field?: HTMLTextAreaElement; active?: (value: boolean) => void; disabled?: boolean; size?: 'pc' | 'touch' } = $props();
  const app = useApp();
  $effect(() => {
    void voice.load();
  });
  const can = $derived(voice.caps?.listen.ok === true);
  let on = $state<'off' | 'starting' | 'on'>('off');
  let level = $state(0);
  let before = '';
  let after = '';
  let original = '';
  let settled: string[] = [];
  let live = '';
  let wrote = '';
  let h: Hearing | null = null;
  let pending = $state(false);

  // Round 27 (item 84): each new word fades in over the box (veil.ts).
  let veil: Veil | null = null;
  function write() {
    if (!field || !field.isConnected || disabled || field.value !== wrote) {
      h?.cancel();
      done();
      return;
    }
    const words = joined(settled, live);
    const r = words ? place(before, words, after) : { text: original, caret: before.length };
    if (veil?.field !== field) {
      veil?.clear();
      veil = new Veil(field);
    }
    veil.show(field.value, r.text, r.caret);
    wrote = r.text;
    field.value = r.text;
    field.dispatchEvent(new CustomEvent('input', { bubbles: true, detail: 'dictation' }));
    field.setSelectionRange(r.caret, r.caret);
  }
  // She typed, sent or the box was cleared: the box is hers again, and what was heard is kept as it is.
  function took() {
    if (h && field && field.value !== wrote) {
      h?.cancel();
      done();
    }
  }
  $effect(() => {
    const f = field;
    if (!f) return;
    const unregister = target(f, () => {
      if (!can || !voice.prefs.shortcut || session.call || voice.ears || disabled || pending || on !== 'off') return;
      void start(true);
      return () => { if (on !== 'off') stop(); };
    });
    f.addEventListener('input', took);
    f.addEventListener('keydown', onKey, true);
    return () => {
      unregister();
      f.removeEventListener('input', took);
      f.removeEventListener('keydown', onKey, true);
    };
  });
  let generation = 0;
  function done(why?: 'denied' | 'no-mic' | 'failed') {
    generation++;
    veil?.clear();
    h = null;
    pending = false;
    stopping = null;
    on = 'off';
    level = 0;
    active?.(false);
    if (voice.ears === 'dictate') voice.ears = null;
    if (why) app.warn(why === 'failed' ? (voice.prefs.model && voice.modelError ? voice.problem : WV.failed) : WV.why(why, voice.caps?.os ?? 'browser'));
  }
  async function start(held = false) {
    if (!can || !field || field.disabled || field.readOnly || disabled || pending || voice.ears || voice.changing || session.call || on !== 'off') return;
    voice.ears = 'dictate';
    active?.(true);
    original = field.value;
    const a = field.selectionStart ?? original.length;
    const z = field.selectionEnd ?? a;
    before = original.slice(0, a);
    after = original.slice(z);
    settled = [];
    live = '';
    wrote = original;
    measure();
    on = 'starting';
    const attempt = generation;
    const s = await voice.engine();
    if (attempt !== generation || on !== 'starting') return;
    if (!field.isConnected || disabled || field.value !== original) return done();
    voice.hush();
    // r23-dictionary: this hearing's words: hints for the recogniser, and the spelling put back as she speaks.
    const d = dictation(app);
    const me: { h?: Hearing } = {};
    me.h = s.listen(
      {
        idle: () => {
          if (!held && h === me.h && on === 'on') stop();
        },
        part: (t) => {
          if (h !== me.h) return;
          live = d.correct(voice.clean(t));
          if (stopping !== me.h) on = 'on';
          write();
        },
        final: (t) => {
          if (h !== me.h) return;
          settled = [...settled, d.correct(voice.clean(t))];
          live = '';
          if (stopping !== me.h) on = 'on';
          write();
        },
        level: (n) => (level = n),
        end: (why) => {
          if (h === me.h) done(why);
        },
      },
      voice.language,
      d.hints,
    );
    h = me.h;
    if (on === 'starting') on = 'on';
    field.focus();
  }
  // The pill's width: the light and the bars (50 px), the longer of its two words and 13 px after it, measured from the
  // words as they are laid out (a look's own typeface changes it).
  let w1: HTMLElement | undefined = $state();
  let w2: HTMLElement | undefined = $state();
  let wide = $state(118);
  function measure() {
    const w = Math.max(w1?.offsetWidth ?? 0, w2?.offsetWidth ?? 0);
    if (w) wide = Math.ceil(50 + w + 13);
  }
  $effect(() => {
    if (w1 && w2) measure();
  });
  const calm = () => document.documentElement.getAttribute('data-effects') === 'off' || matchMedia('(prefers-reduced-motion: reduce)').matches;
  // The phone's strip grows up out of its key (300 ms) and folds back into it, quicker (180 ms).
  function grow(_: Element): TransitionConfig {
    if (calm()) return { duration: 120, css: (t) => `opacity:${t}` };
    return { duration: 300, easing: (t) => 1 - Math.pow(1 - t, 3), css: (t) => `opacity:${Math.min(1, t * 2)};transform:scale(${0.6 + 0.4 * t});transform-origin:50% 100%` };
  }
  function fold(n: Element): TransitionConfig {
    if (calm()) return { duration: 120, css: (t) => `opacity:${t}` };
    return scale(n, { duration: 180, start: 0.85, easing: cubicIn });
  }
  // Stopped and keeping its words: the last of them may still come.
  let stopping: Hearing | null = null;
  function stop() {
    const x = h;
    stopping = x;
    on = 'off';
    pending = !!x;
    if (x) x.stop();
    else done();
    field?.focus();
  }
  function discard() {
    veil?.clear();
    const x = h;
    h = null;
    x?.cancel();
    if (field) {
      field.value = original;
      wrote = original;
      field.dispatchEvent(new CustomEvent('input', { bubbles: true, detail: 'dictation' }));
      field.setSelectionRange(before.length, before.length);
      field.focus();
    }
    done();
  }
  // Never keep recording into a disabled composer or a different destination.
  $effect(() => {
    if ((disabled || !can) && (pending || on !== 'off')) {
      const x = h;
      done();
      x?.cancel();
    }
  });
  // Leaving the box (another thread, the page closing) stops and keeps what was heard.
  $effect(() => () => {
    veil?.clear();
    if (h || on !== 'off') {
      const x = h;
      done();
      x?.cancel();
    }
  });
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && on !== 'off') {
      e.preventDefault();
      e.stopPropagation();
      discard();
    }
  }
</script>

<!-- Round 27 (lane motion, item 84; drawing r27-notes/16-dictation.html, Sam's A, grows into the pill): one key that
     moves between its states. Pressed, the mic key widens into the Listening pill, the mic shrinks into the light, the
     level's bars rise one after another and Starting gives way to Listening; the discard X slides in beside it.
     Stopping folds it back, quicker. On a phone the key fills and the strip grows up out of it. -->
{#if pending && voice.prefs.model}
  <button class="btn out k" aria-label="Cancel transcription" onclick={() => h?.cancel()}>Transcribing… ×</button>
{:else if can}
  {#if size === 'touch'}
    <button class="ib vdk touch k" class:on={on !== 'off'} aria-label={on === 'off' ? WV.dictate : WV.stopDictating} data-tip={on === 'off' ? WV.dictateTip : undefined} aria-disabled={on === 'off' ? disabled : undefined} onclick={() => (on === 'off' ? void start() : stop())} onkeydown={onKey}><VIcon name="mic" size={19} /></button>
    {#if on !== 'off'}
      <span class="vdstrip vd27" class:rec={on === 'on'} role="status" in:grow out:fold>
        <span class="vlight" aria-hidden="true"></span>
        <Level n={level} bars={7} />
        <span class="vdword" aria-hidden="true"><span class="vd1">{WV.starting}</span><span class="vd2">{WV.listening}</span></span>
        <span class="vdsr">{on === 'starting' ? WV.starting : WV.listening}</span>
        <button class="vdx k" aria-label={WV.discardDictation} onclick={discard}><VIcon name="x" size={16} /></button>
      </span>
    {/if}
  {:else}
    <span class="vdg {size}" class:on={on !== 'off'} class:rec={on === 'on'} role={on === 'off' ? undefined : 'group'} aria-label={on === 'off' ? undefined : WV.listening} style:--vd-w="{wide}px">
      <button class="vdx k" aria-label={WV.discardDictation} data-tip="{WV.discardDictation}|Esc" tabindex={on === 'off' ? -1 : undefined} aria-hidden={on === 'off' ? 'true' : undefined} inert={on === 'off'} onclick={discard} onkeydown={onKey}><VIcon name="x" size={14} /></button>
      <button class="vdp k {on === 'off' ? 'ib vdk' : 'vdstop'}" aria-label={on === 'off' ? WV.dictate : WV.stopDictating} data-tip={on === 'off' ? WV.dictateTip : WV.stopDictating} aria-disabled={on === 'off' ? disabled : undefined} onclick={() => (on === 'off' ? void start() : stop())} onkeydown={onKey}>
        <span class="vdmic"><VIcon name="mic" size={16} /></span>
        <span class="vlight" aria-hidden="true"></span>
        <Level n={level} bars={5} />
        <span class="vdword" aria-hidden="true"><span class="vd1" bind:this={w1}>{WV.starting}</span><span class="vd2" bind:this={w2}>{WV.listening}</span></span>
        {#if on !== 'off'}<span class="vdsr">{on === 'starting' ? WV.starting : WV.listening}</span>{/if}
      </button>
    </span>
  {/if}
{/if}
