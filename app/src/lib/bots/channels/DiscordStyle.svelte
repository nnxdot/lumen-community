<script lang="ts">
  import type { DiscordStyle } from '../../protocol/types';
  import ThreadArt from '../../ui/ThreadArt.svelte';
  let { saved, save, busy }: { saved: DiscordStyle; save:(v: DiscordStyle)=>Promise<boolean>; busy:boolean } = $props();
  let draft = $state<DiscordStyle>();
  const levels = ['Off','Natural','Often'];
  const controls = [
    ['length','Length',['Short','Balanced','Detailed']],
    ['humor','Humor',levels],
    ['emoji','Emoji',levels],
  ] as const;
  async function apply() {
    if (draft && await save({...draft,memory:draft.remember ? draft.memory : ''})) draft=undefined;
  }
</script>

<section class="discord-style" aria-label="Discord personality">
  <button class="head k" aria-expanded={!!draft} onclick={()=>draft=draft?undefined:{...saved}}>
    <span class="art"><ThreadArt kind="discord"/></span>
    <span><b>Personality</b><small>{saved.preset} · {saved.length} replies{saved.remember?' · Memory on':''}</small></span>
    <span class="edit">{draft?'Close':'Edit'}</span>
  </button>
  {#if draft}
    {@const d = draft}
    <div class="options">
      <div class="presets" role="group" aria-label="Personality preset">
        {#each ['Lumi','Casual','Professional','Sarcastic','Concise','Custom'] as preset}
          <button class="k" aria-pressed={d.preset===preset} onclick={()=>draft!.preset=preset}>{preset}</button>
        {/each}
      </div>
      {#if d.preset==='Custom'}
        <textarea aria-label="Custom voice" bind:value={draft.custom} maxlength="500" rows="3" placeholder="Use dry humor and plain language."></textarea>
      {/if}
      {#each controls as [key,title,items]}
        <div class="setting">
          <strong>{title}</strong>
          <div class="choices" role="group" aria-label={title}>
            {#each items as value}
              <button class="k" aria-pressed={d[key]===value} onclick={()=>draft![key]=value}>{value}</button>
            {/each}
          </div>
        </div>
      {/each}
      <div class="setting">
        <strong>Personal memory</strong>
        <button class="chn-sw k" role="switch" aria-label="Public chat memory" aria-checked={d.remember} onclick={()=>draft!.remember=!d.remember}><span class="bx"></span></button>
      </div>
      {#if d.remember}
        <textarea aria-label="Public preferences" maxlength="800" rows="3" bind:value={draft.memory} placeholder="I prefer TypeScript examples and metric units."></textarea>
      {/if}
      <small>{saved.remember&&!d.remember?'Saving will delete your saved preferences.':'Only add details you would share publicly. Your agent can use these settings in every Discord channel while this is your default bot. Project chats stay separate.'}</small>
      <div class="end">
        <button class="btn out sm k" onclick={()=>draft=undefined}>Cancel</button>
        <button class="btn pri sm k" disabled={busy||(d.preset==='Custom'&&!d.custom.trim())} aria-label="Save personality" onclick={apply}>Save</button>
      </div>
    </div>
  {/if}
</section>

<style>
  section{container-type:inline-size;min-width:0;border:1px solid var(--rule);border-radius:var(--radius-12);background:linear-gradient(115deg,color-mix(in srgb,var(--color-acc) 8%,transparent),transparent);font-size:13px;margin-top:6px}
  .head,.setting,.end{display:flex;align-items:center;gap:8px;justify-content:space-between}
  .head{width:100%;text-align:left;color:var(--tx);padding:9px 11px;min-height:44px}
  .art{width:42px;height:36px;display:grid;place-items:center}
  .art :global(svg){width:100%;height:100%}
  small{display:block;font-size:12px;color:var(--m1);line-height:1.45}
  .edit{margin-inline-start:auto;color:var(--color-acc-tx);font-weight:600}
  .options{display:grid;grid-template-columns:minmax(0,1fr);padding:0 10px 10px;gap:10px}
  .presets,.choices{display:flex;flex-wrap:wrap;gap:3px}
  .choices{flex:1;max-width:245px;width:100%}.choices button,.presets button{white-space:nowrap;min-width:max-content}
  .presets button,.choices button{color:var(--m1);border-radius:var(--radius-8);min-height:32px;flex:1;padding:4px 6px;font-size:12px}
  .presets button{flex:1 0 30%;border:1px solid var(--rule)}
  .options [aria-pressed=true]{background:color-mix(in srgb,var(--color-acc) 14%,transparent);color:var(--color-acc-tx);font-weight:600}
  textarea{box-sizing:border-box;min-width:0;width:100%;background:var(--s1);color:var(--tx);border:1px solid var(--rule);border-radius:var(--radius-8);resize:vertical;padding:9px;font:inherit}
  .end{justify-content:flex-end;flex-wrap:wrap}
  @container(max-width:300px){.art{display:none}.setting:has(.choices){display:grid;grid-template-columns:minmax(0,1fr);gap:3px}.choices{max-width:none}.choices button{padding-inline:3px}.presets button{flex-basis:42%}}
  @container(max-width:225px){.choices button{font-size:11px}}
  @media(pointer:coarse){.options button:not(.chn-sw){min-height:42px}textarea{font-size:16px}}
</style>
