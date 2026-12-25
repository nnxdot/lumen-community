<script lang="ts">
  import {active,habits} from './insights';
  import BotFace from './BotFace.svelte';
  import Icon from '../ui/Icon.svelte';
  import { untrack } from 'svelte';
  import type { Bot, BotSearchHit } from '../protocol/types';
  import { useApp } from '../state/context';
  import { readBrief, writeBrief } from './overview';
  import { bots } from './bots.svelte';
  let { bot }: { bot: Bot } = $props();
  const app = useApp();
  const b = bots(app);
  // The brief is the existing engine-backed, editable part of the bot's memory.
  // Never overwrite its separate, file-based memory or synthesize recalled facts.
  let base = $state(untrack(() => bot.brief));
  const initial = untrack(() => readBrief(bot.brief));
  let text = $state(initial.instructions);
  let notes = $state(initial.notes);
  const pending = $derived(writeBrief(text,notes));
  const invalid = $derived(notes.some(n => !n.trim()) || pending.length > 8000);
  const list=$derived([...app.shells.values()]);
  const suggestions=$derived(habits(list,app.minute));
  const choices=$derived(active(list,app.minute));
  let main=$state('');
  function pin(value:string){
    const clean=value.replace(/[\r\n]+/g,' ').trim();
    if(clean && !notes.includes(clean)){notes.push(clean);saved=false}
  }
  let busy = $state(false);
  let saved = $state(false);
  let query = $state('');
  let results = $state<BotSearchHit[] | null>(null);
  let error = $state(false);
  $effect(() => {
    const words = query.trim();
    const id = bot.id;
    results = null;
    error = false;
    if (!words) return;
    let active = true;
    const timer = setTimeout(async () => {
      try {
        const r = await app.engine.call('bot.search', { id, query: words, limit: 40 });
        if (active) results = r.hits.filter(h => h.botId === id && h.file);
      } catch { if (active) error = true; }
    },250);
    return () => { active = false; clearTimeout(timer); };
  });
  async function save() {
    if (busy || invalid || base !== bot.brief) return;
    busy = true;
    const updated = await b.put({ id: bot.id, brief: pending });
    busy = false;
    if (updated) {
      base = updated.brief;
      ({ instructions: text, notes } = readBrief(base));
      saved = true;
    }
  }
</script>

<div class="bo-scroll">
  <div class="bo bot-memory">
    <div class="memory-intro">
      <div class="book" aria-hidden="true">
        <BotFace {bot} size="big" px={44}/>
        <svg viewBox="0 0 88 40" stroke="currentColor" fill="var(--color-raise)" stroke-width="2" stroke-linejoin="round" stroke-linecap="round">
          <path fill="var(--color-acc-pale)" d="M6 7q19-3 38 6 18-8 38-6v25q-22-2-38 4-19-6-38-4Z"/>
          <path d="M44 33Q29 26 10 28V3Q28 2 44 10q15-8 34-7v25q-21-2-34 5V10"/>
          <path d="M18 11l17 3m-17 4 11 2m26-5 14-3m-14 9 10-2"/>
        </svg>
      </div>
      <div><h2>{bot.name}’s memory</h2><p>Instructions and pinned notes guide future jobs. Keep passwords and keys out of them.</p></div>
    </div>
    <section class="memory-edit">
    <h3><Icon name="pencil" size={15} />Standing instructions</h3>
    <textarea class="field area" rows="5" aria-label="Standing instructions" maxlength="8000" disabled={busy} bind:value={text} oninput={() => saved = false}></textarea>
    <div class="bo-title"><h3><Icon name="bookmark" size={15}/>Pinned notes</h3>
      <button class="lk k" disabled={busy} onclick={() => { notes.push(''); saved = false; }}>Add note</button>
    </div>
    {#if notes.length === 0}<p class="example">Pin a preference, like “Use short summaries for test failures.”</p>{/if}
    {#each notes as _, i (i)}
      <div class="bo-row">
        <input class="field" aria-label={'Note ' + (i+1)} disabled={busy} bind:value={notes[i]} maxlength="8000" oninput={() => saved = false}/>
        <button class="lk k" disabled={busy} onclick={() => { notes.splice(i,1); saved = false; }}>Remove</button>
      </div>
    {/each}
    <details>
      <summary>Suggested preferences</summary>
      <p>Based on threads updated in the last 30 days. Review the wording above and save to use it in future jobs.</p>
      {#each suggestions as h}
        {@const project=app.project(h.id)?.name}
        {@const suggestion='Prefer '+app.agentName(h.agent)+' for '+project+'.'}
        {#if project}<button class="lk k" disabled={busy||notes.includes(suggestion)} onclick={()=>pin(suggestion)}>+ {suggestion} ({h.count} of {h.total} threads)</button>{/if}
      {/each}
      <label>When I say “my main thread”<select class="field" style="width:100%" bind:value={main}>
        <option value="">Choose a thread</option>{#each choices as s}<option value={s.id}>{app.project(s.projectId)?.name??'No project'} · {s.title}</option>{/each}
      </select></label>
      <button class="lk k" disabled={!main || busy || !choices.some(s=>s.id===main)} onclick={()=>{
        notes=notes.filter(n=>!n.startsWith('My main thread ID is ')); pin('My main thread ID is '+main+'. Verify it is active before use.');
      }}>Add to pinned notes</button>
    </details>
    <small class="mem-count"><span>{pending.length.toLocaleString()} / 8,000 characters</span>{#if base !== pending}Unsaved changes{/if}</small>
    {#if invalid}<p role="alert">{pending.length > 8000 ? 'Shorten the brief or notes before saving.' : 'Fill in or remove empty notes.'}</p>{/if}
    <div class="bo-actions">
      <button class="btn pri k" disabled={busy || invalid || base !== bot.brief || base === pending} onclick={save}>Save instructions</button>
      {#if base !== bot.brief}
        <span role="status">The brief changed elsewhere.</span>
        <button class="btn out k" onclick={() => { base = bot.brief; ({ instructions: text, notes } = readBrief(base)); saved = false; }}>Load latest</button>
      {:else if saved}<span role="status">Saved</span>{/if}
    </div>
    </section>
    <h3><Icon name="search" size={16}/>Memory files</h3>
    <input class="field" type="search" placeholder="Search this bot’s memory" aria-label="Search memory files" bind:value={query}/>
    {#if query.trim()}
      {#if error}<p role="alert">Couldn’t search memory.</p>
      {:else if results === null}<p>Searching…</p>
      {:else if !results.length}<p>No memory files in these results.</p>
      {:else}
        {#each results as hit, i (i)}
          <div class="bo-panel"><strong>{hit.file}</strong><p>{hit.snippet}</p></div>
        {/each}
      {/if}
    {/if}
  </div>
</div>

<style>
  .memory-intro { display:flex; align-items:center; gap:14px; margin-bottom:4px; }
  .memory-intro h2 { font-size:19px; margin-bottom:4px; }
  .book { position:relative; width:76px; height:66px; display:flex; justify-content:center; flex:none; }
  .book svg { position:absolute; width:100%; bottom:0; color:var(--color-acc-tx); }
  .memory-edit { display:flex; flex-direction:column; gap:10px; padding:clamp(12px,3vw,20px); border:1px solid var(--color-line); border-radius:var(--radius-16); background:var(--color-raise); }
  .bot-memory h3 { display:flex; align-items:center; gap:7px; }
  .bot-memory h3 :global(.ic) { color:var(--color-acc-tx); }
  .bot-memory > h3 { margin-top:10px; }
  .memory-edit textarea { line-height:1.55; margin:0; padding:12px; }
  .memory-edit .example { border-left:2px solid var(--color-acc); padding-left:10px; }
  .memory-edit .mem-count { display:flex; flex-wrap:wrap; justify-content:space-between; gap:6px; }
</style>
