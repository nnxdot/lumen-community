<script lang="ts">
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import type { Access, Agent, Bot, BotNote, Params, Reply, ThreadShell } from '../../protocol/types';
  import { accessName } from '../../words';
  import { clock } from '../when';
  import { openFromBots } from '../open';
  import DiscordBubble from '../DiscordBubble.svelte';
  import BotFace from '../BotFace.svelte';
  import { discordReview } from '../discord-message';
  import Icon from '../../ui/Icon.svelte';
  import ThreadArt from '../../ui/ThreadArt.svelte';
  import '../../ui/thread-note.css';

  type Destination = NonNullable<Params<'channel.lumi'>['destination']>;
  type Report = NonNullable<Reply<'channel.lumi'>['reports']>[number];
  let { note, bot, at, legacy }: { note: BotNote; bot: Bot; at?: number; legacy?: Report } = $props();
  const app = useApp();
  let report = $state<Report>();
  let receipt = $state('');
  let sent = $state<string>();
  let error = $state('');
  let busy = $state(false);
  let page = $state<'review' | 'choose' | 'new'>('review');
  let query = $state('');
  let selected = $state<Destination>();
  let showDone = $state(false);
  let machineId = $state('');
  let projectId = $state('');
  let agentId = $state('');
  let title = $state('');
  let access = $state<Access>('auto');
  let agents = $state.raw<Agent[]>([]);
  let loading = $state(false);
  const levels: Access[] = ['plan','acceptEdits','auto','fullAccess'];
  const computers = $derived(app.machines.filter(m => m.online));
  const projects = $derived(app.projects.filter(p => p.machineId === machineId && !p.moved));
  const available = $derived(agents.filter(a => a.installed && !a.bot));
  const message = $derived(report && discordReview(report.request, report.report));
  const expired = $derived(message?.posts.some(post => post.files.some(file => {
    const ex = new URL(file.url).searchParams.get('ex');
    return ex && /^[\da-f]{8,}$/i.test(ex) && parseInt(ex,16)*1000 <= app.minute;
  })));
  const choices = $derived([...app.shells.values()].filter(t =>
    !t.sideOf && !t.archived && !app.isBot(t.agentId) && app.machine(t.machineId)?.online && (!legacy || app.machine(t.machineId)?.self)
  ).sort((a,b) => Number(a.done)-Number(b.done) || Number(b.id===report?.suggested)-Number(a.id===report?.suggested) || b.updatedAt-a.updatedAt));
  const matches = $derived(choices.filter(t =>
    [t.title,app.project(t.projectId)?.name,app.machine(t.machineId)?.name,t.id].some(v => v?.toLowerCase().includes(query.trim().toLowerCase()))
  ));
  const done = $derived(matches.filter(t => t.done));
  const target = $derived(choices.find(t => t.id === selected?.threadId));
  const fresh = $derived(!!selected && !selected.threadId);
  const valid = $derived(selected && (fresh ? computers.some(m => m.id === selected?.machineId) :
    target && target.access === selected.access && target.machineId === selected.machineId));
  function choose(t: ThreadShell) {
    selected = {machineId:t.machineId, threadId:t.id, access:t.access};
    page = 'review';
  }
  async function load() {
    error = '';
    try {
      const info = await app.engine.call('channel.lumi', {op:'local',botId:bot.id,nonce:note.entryId});
      report = info.reports?.find(r => r.nonce === note.entryId && r.botId === bot.id);
      if (!report) { receipt='Report no longer available. Check the latest reply.'; return; }
      // For review only. Look at the owner's words, never the quoted posts.
      const name = report.request.match(/\b(?:to|into|in|with) (?:(?:the|my|your) )?(?:main )?([^\n]{1,80}?) thread[.!?]?$/i)?.[1].trim().toLowerCase();
      const active = choices.filter(t => !t.done);
      const titles = active.filter(t => t.title.trim().toLowerCase() === name);
      const byProject = active.filter(t => app.project(t.projectId)?.name.trim().toLowerCase() === name);
      const match = active.find(t => t.id === report?.suggested) ??
        (titles.length===1 ? titles[0] : titles.length===0 && byProject.length===1 ? byProject[0] : undefined);
      if (match) choose(match);
      const last = match ?? byProject[0] ?? active[0];
      machineId = last?.machineId ?? computers.find(m => m.self)?.id ?? computers[0]?.id ?? '';
      projectId = last?.projectId ?? '';
      title = message?.posts[0]?.text.trim().split('\n')[0].slice(0,80) || 'Discord bug report';
    } catch { error='Couldn’t load the report.'; }
  }
  onMount(() => {
    if (legacy) { report=legacy; page='choose'; }
    else if (note.title === 'Discord receipt') { receipt=note.text ?? 'Report handled.'; sent=note.threadId; }
    else void load();
  });
  $effect(() => {
    if (page !== 'new') return;
    const id = machineId;
    let stale = false;
    loading = true;
    agents = [];
    const options = app.machine(id)?.self ? Promise.resolve({agents:app.agents}) :
      app.engine.call('set.machine',{machineId:id}).then(r => ({agents:r.cached ? [] : r.agents}));
    void options.then(r => {
      if (stale) return;
      agents=r.agents;
      if (!available.some(a => a.id === agentId)) agentId = available[0]?.id ?? '';
    }).catch(() => { if (!stale) agentId=''; }).finally(() => { if (!stale) loading=false; });
    return () => { stale=true; };
  });
  function reviewNew() {
    if (!agentId || !title.trim() || loading) return;
    selected = {machineId, agentId, title:title.trim(), access, ...(projectId ? {projectId} : {})};
    page = 'review';
  }
  async function decide(send: boolean) {
    if (busy || !report || (send && !valid)) return;
    busy = true;
    try {
      const r=await app.engine.call('channel.lumi',{op:send?'deliver':'decline',botId:bot.id,nonce:report.nonce,
        ...(send && selected ? legacy ? {threadId:selected.threadId,access:selected.access} : {destination:selected} : {})});
      sent = r.threadId;
      receipt = r.receipt ?? 'Delivery unconfirmed. Check the thread before sending again.';
    } catch (e) { receipt='No confirmation. Check the thread before sending again. '+String(e); }
    finally { busy=false; }
  }
</script>

<section aria-label="Discord report">
  {#if message && !receipt}
    <div class="brun me end"><DiscordBubble {message}/></div>
  {/if}
  <div class="brun bot end">
    <div class="bwho"><BotFace {bot} size="conv" /><b class="ell bidi">{bot.name}</b>{#if at}<time>{clock(at)}</time>{/if}</div>
    <div class="thread-note">
      <div class="note-head">
        <span class="note-art"><ThreadArt kind="report" /></span>
        <div class="note-label" aria-live="polite">
          {#if receipt}
            <strong>{receipt}</strong>
            {#if sent}{app.shells.get(sent)?.title ?? ''}{/if}
          {:else if !report}
            {error || 'Loading report…'}
          {:else if page !== 'review'}
            <strong>{page === 'choose' ? 'Choose a thread' : 'New thread'}</strong>
            {page === 'choose' ? 'Unfinished threads first' : 'Review before creating'}
          {:else if selected && valid}
            <strong>{fresh ? 'Create “'+selected.title+'”?' : 'Send to '+(target?.title || 'Untitled thread')+'?'}</strong>
            {app.project(target?.projectId ?? selected.projectId)?.name ?? 'No project'} · {app.machine(selected.machineId)?.name} · {app.agentName(target?.agentId ?? selected.agentId ?? '')} ·
            <span class:full={selected.access==='fullAccess'}>{accessName(selected.access)}</span>{target?.done ? ' · Done' : ''}
          {:else}
            <strong>Where should I send this?</strong>
            {selected ? 'The destination changed. Choose again.' : 'Choose an existing or new thread.'}
          {/if}
        </div>
        {#if receipt}
          {#if sent && app.shells.has(sent)}<button class="lk k" onclick={() => sent && openFromBots(app,sent,'thread')}>Open thread</button>{/if}
        {:else if error}
          <button class="lk k" onclick={load}>Try again</button>
        {:else if report && page !== 'review'}
          <button class="lk k" onclick={() => page='review'}>Back</button>
        {:else if report}
          <div class="note-actions">
            <div class="note-tools">
              {#if valid}<button class="btn k" disabled={busy} onclick={() => decide(true)}><Icon name="check" size={14}/>{fresh ? 'Create & send' : 'Send once'}</button>{/if}
              <button class="btn k" disabled={busy} onclick={() => {query='';page='choose';}}>{valid?'Change':'Choose thread'}</button>
            </div>
            <button class="btn k note-close" aria-label="Decline report" data-tip="Decline report" disabled={busy} onclick={() => decide(false)}><Icon name="x" size={16}/></button>
          </div>
        {/if}
      </div>
      {#if !receipt && expired}<p class="warning">A Discord file link has expired. Ask for a fresh copy if you need the file.</p>{/if}
      {#if !receipt && page === 'choose'}
        <div class="picker">
          <div class="tools">
            <input class="field" type="search" placeholder="Thread or project" aria-label="Search threads or projects" bind:value={query}/>
            {#if !legacy}<button class="lk k" onclick={() => page='new'}>＋ New thread</button>{/if}
          </div>
          <div class="choices">
            {#each matches.filter(t => !t.done) as t (t.id)}{@render row(t)}{/each}
            {#if done.length}
              <button class="lk k" aria-expanded={showDone} onclick={() => showDone=!showDone}>{showDone?'⌄':'›'} Done ({done.length})</button>
              {#if showDone}{#each done as t (t.id)}{@render row(t)}{/each}{/if}
            {/if}
            {#if !matches.length}<small>No matching threads on connected computers.</small>{/if}
          </div>
        </div>
      {:else if !receipt && page === 'new'}
        <div class="picker form">
          <label class="wide">Thread title<input class="field" maxlength="80" bind:value={title}/></label>
          <label>Computer<select class="field" bind:value={machineId} onchange={() => {projectId='';agentId='';}}>
            {#each computers as m}<option value={m.id}>{m.name}</option>{/each}
          </select></label>
          <label>Project<select class="field" bind:value={projectId}><option value="">No project</option>
            {#each projects as p}<option value={p.id}>{p.name}</option>{/each}
          </select></label>
          <label>Agent<select class="field" bind:value={agentId} disabled={loading || !available.length}>
            {#if !available.length}<option value="">{loading?'Loading…':'Unavailable'}</option>{/if}
            {#each available as agent}<option value={agent.id}>{agent.name}</option>{/each}
          </select></label>
          <label>Access<select class="field" bind:value={access}>{#each levels as level}<option value={level}>{accessName(level)}</option>{/each}</select></label>
          <div class="tools wide"><button class="lk k" onclick={() => page='choose'}>Existing threads</button>
            <div class="note-tools"><button class="btn k" disabled={loading || !title.trim() || !agentId || !machineId} onclick={reviewNew}>Review</button></div>
          </div>
        </div>
      {/if}
    </div>
  </div>
</section>
{#snippet row(t: ThreadShell)}
  <button class="choice k" aria-pressed={selected?.threadId===t.id} onclick={() => choose(t)}>
    <span><b>{t.title || 'Untitled thread'}</b><small>{app.project(t.projectId)?.name ?? 'No project'} · {app.machine(t.machineId)?.name} · {accessName(t.access)}</small></span>
    {#if t.id===report?.suggested && !t.done}<small>Suggested</small>{/if}
    {#if selected?.threadId===t.id}<Icon name="check" size={16}/>{/if}
  </button>
{/snippet}

<style>
  section,.thread-note { width:100%; min-width:0; overflow-wrap:anywhere; }
  .picker { border-top:1px solid var(--color-rule); padding:10px; background:var(--color-raise); border-radius:0 0 var(--radius-12) var(--radius-12); }
  .tools,.choice { display:flex;align-items:center;gap:8px;justify-content:space-between; }
  .choices { margin-top:6px;max-height:32dvh;overflow:auto;overscroll-behavior:contain; }
  .choice { width:100%;text-align:start;padding:7px 9px;border-radius:var(--radius-8);font-size:13px; }
  .choice span { flex:1; min-width:0; }
  .choice:hover {background:var(--color-hov)}
  .choice[aria-pressed=true] { background:color-mix(in srgb,var(--color-acc) 10%,transparent);color:var(--color-acc-tx); }
  .form { display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:9px; }
  .wide { grid-column:1/-1; }
  .field { display:block;width:100%;min-width:0;font-size:13px;padding:7px 8px; }
  label .field { margin-top:4px;color:var(--color-tx); }
  small,label {display:block;color:var(--color-m1);font-size:12px}
  .lk {flex:none;min-height:32px;font-size:12.5px;color:var(--color-acc-tx)}
  .warning,.full {color:var(--color-amber);font-weight:600}
  .warning {padding:0 12px 10px;margin:0;font-size:12px}
  button:disabled {opacity:.55}
  @container note (max-width:470px) {
    .thread-note .note-head {flex-wrap:wrap}
    .thread-note .note-label {flex-basis:65%}
    .thread-note .note-actions {margin-inline-start:auto}
  }
  @media(pointer:coarse){.lk,.field,.choice {min-height:44px} .field {font-size:16px}}
</style>
