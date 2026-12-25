<script lang="ts">
  import CodePalette from '../../theme/CodePalette.svelte';
  // Settings → Appearance → Text (PLATFORM-37, SHELL-28; round 23, settings, lane look, polish 4; moved here from
  // General's "Text in threads"): the size of what agents and the person write in a thread and the size of code there,
  // each one slider with four stops (Small, Default, Large, Larger) between a small and a large A, and its typeface as a
  // menu. Under them a line of thread text and a line of code, one of the thread's own blocks, so the root's choice
  // changes it as the slider moves. Reset text once anything differs from the first. Lumen's own words keep their sizes
  // (UI-RULES.md stays locked). This device's own, so it shows without the engine.
  import { useApp } from '../../state/context';
  import { W9 } from './words-r9';
  import { WL } from './words-r23s-look';
  import PickRow from './PickRow.svelte';
  import { FACES, SIZES, TEXT_FIRST, isFirstText, setText, textNow, type Face, type Size, type TextLook } from './prefs-r9';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  let t = $state<TextLook>(textNow());
  function change(p: Partial<TextLook>) {
    t = { ...t, ...p };
    setText(t);
  }
  function reset() {
    t = { ...TEXT_FIRST };
    setText(t);
    app.say(W9.textReset);
  }
  const faceOpts = FACES.map((f) => ({ id: f, label: W9.faces[f] }));
  const sliders = $derived([
    { key: 'size' as const, id: 'tx-size', label: WL.textSize, help: WL.textHelp, now: t.size },
    { key: 'code' as const, id: 'tx-code', label: WL.codeSize, help: '', now: t.code },
  ]);
</script>


<div class="hdr"><h4 class="hd">{WL.text}</h4>{#if !isFirstText(t)}<button class="lk k" onclick={reset}>{W9.resetText}</button>{/if}</div>
<div class="card txcard apx" class:touch>
  {#each sliders as s (s.key)}
    {@const i = SIZES.indexOf(s.now)}
    <div class="srow ap-tx">
      <label class="sl" id={s.id} for="{s.id}-in">{s.label}{#if s.help && !touch}<small>{s.help}</small>{/if}</label>
      {#if touch}<span class="accnow" aria-hidden="true">{W9.sizes[s.now]}</span>{/if}
      <span class="ap-slide">
        <span class="ap-a sm" aria-hidden="true">A</span>
        <span class="ap-track" style:--p="{(i / (SIZES.length - 1)) * 100}%">
          <input
            id="{s.id}-in"
            class="ap-range k"
            type="range"
            min="0"
            max={SIZES.length - 1}
            step="1"
            value={i}
            aria-valuetext={W9.sizes[s.now]}
            oninput={(e) => change({ [s.key]: SIZES[Number((e.currentTarget as HTMLInputElement).value)] as Size })}
          />
          <span class="ap-stops" aria-hidden="true">{#each SIZES as z, n (z)}<i class:on={n <= i}></i>{/each}</span>
        </span>
        <span class="ap-a lg" aria-hidden="true">A</span>
        {#if !touch}<span class="ap-val" aria-hidden="true">{W9.sizes[s.now]}</span>{/if}
      </span>
    </div>
  {/each}
  <PickRow label={WL.typeface} help={touch ? undefined : WL.typefaceHelp} value={W9.faces[t.face]} options={faceOpts} chosen={t.face} onPick={(x) => change({ face: x as Face })} />
  <CodePalette />
  <!-- The sample is the thread's own blocks, so the root's choice applies to it as it does there. -->
  <div class="txsample" aria-hidden="true"><div class="md"><p>{WL.sampleText}</p><pre><code>{WL.sampleCode}</code></pre></div></div>
</div>
