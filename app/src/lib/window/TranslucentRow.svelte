<script lang="ts">
  // Round 12 (lane mica), in Settings → General under Appearance: Translucent sidebar, the window's material behind the
  // thread list (material.svelte.ts). On unless turned off, this computer's own, and absent where the shell cannot show
  // it (a browser, a phone, Linux, Windows 10). While the system has transparency turned off the switch stays and says so.
  // Round 23, settings, lane look: a switch row of Appearance's card (after Background; r9.css `.card > .sw.fl`).
  import Icon from '../ui/Icon.svelte';
  import { knownShell } from '../shell/index';
  import { useApp } from '../state/context';
  import { material, setTranslucent, setSidebarOnly, strength } from './material.svelte';
  import { WM } from '../words-material';

  const app = useApp();
  const held = $derived(material.want && !material.on);
  let pending = $state(false);
  const mode = $derived(!material.want ? 'Solid' : material.glass ? 'Frosted glass' : 'Mica');
  async function pick(choice: string) {
    pending = true;
    try { await setTranslucent(choice !== 'Solid', knownShell ?? undefined, choice === 'Frosted glass'); }
    finally { pending = false; }
  }
</script>

{#snippet scope()}
  <div class="scope">
    <span>Apply to</span>
    <div class="choices" role="group" aria-label="Transparency area">
      {#each ['Sidebar only', 'Whole app'] as label, i}
        <button class="k" aria-pressed={material.sidebarOnly === (i === 0)} onclick={() => setSidebarOnly(i === 0)}>{label}</button>
      {/each}
    </div>
  </div>
{/snippet}

{#if material.can && app.os === 'windows' && material.supportsGlass}
  <section class="materials">
    <b>Window material</b>
    <div class="choices" role="group" aria-label="Window material">
      {#each ['Solid','Mica','Frosted glass'] as choice}
        <button class="k" disabled={pending} aria-pressed={choice === mode} onclick={() => pick(choice)}>{choice}</button>
      {/each}
    </div>
    <p>{held ? WM.systemOff(app.os) : !material.want ? 'Use the theme’s solid backgrounds.' : material.glass ? 'Blur the windows behind Lumen.' : 'Use a subtle tint from your wallpaper.'}</p>
    {#if material.want}
      {@render scope()}
      <label>Transparency strength <output>{material.strength}%</output>
        <input aria-label="Transparency strength" type="range" min="0" max="100" value={material.strength} disabled={held} oninput={e => strength(e.currentTarget.valueAsNumber)}/>
      </label>
    {/if}
  </section>
{:else if material.can}
  <button class="fl sw k" role="switch" aria-checked={material.want} onclick={() => setTranslucent(!material.want, knownShell ?? undefined)}>
    <span class="bx" class:on={material.want}>{#if material.want}<Icon name="check" size={10} />{/if}</span>
    <span class="swt"><b>{WM.translucent}</b><span>{held ? WM.systemOff(app.os) : WM.help(app.os)}</span></span>
  </button>
  {#if material.want}<div class="materials">{@render scope()}</div>{/if}
{/if}

<style>
  .materials { display:grid; grid-template-columns:minmax(0,1fr); gap:9px; padding:14px; font-size:13px; }
  .scope { display:flex; gap:6px 16px; align-items:center; flex-wrap:wrap; }
  .choices {display:flex; width:fit-content; flex-wrap:wrap; max-width:100%; gap:3px; border-radius:var(--radius-10); background:var(--color-s1); padding:3px;}
  .materials .choices button.k {
    display:grid; place-items:center; text-align:center; min-height:29px; min-width:0;
    line-height:1.35; padding:5px 14px; border-radius:var(--radius-8); font-weight:500;
  }
  @media(pointer:coarse) { .materials .choices button.k { min-height:44px; } }
  @container setpane (max-width:420px) { .materials .choices button.k { padding-inline:9px; } }
  .materials .choices button.k[aria-pressed=true] { background:var(--color-raise); color:var(--color-acc-tx); box-shadow:0 0 0 1px var(--color-rule); }
  p { color:var(--color-m1); }
  output { float:right; font-variant-numeric:tabular-nums; }
  input { display:block; width:100%; margin:8px 0 0; accent-color:var(--color-acc); }

  /* As Open links in Lumen's switch (preview/LinksRow.svelte): the name over its help, at the card's own sizes. */
  .swt {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
    overflow-wrap: anywhere;
  }
  .swt b {
    font-weight: 500;
    color: var(--color-tx);
    font-size: 13px;
  }
  .swt span {
    color: var(--color-m1);
    font-size: 12.5px;
  }
</style>
