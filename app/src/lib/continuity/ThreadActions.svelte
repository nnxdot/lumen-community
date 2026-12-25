<script lang="ts">
  import { useApp } from '../state/context';
  import { agentsOn } from '../state/machine-agents.svelte';
  import { retryWith } from '../state/work.svelte';
  import { brief, latest, diagnose, canSwitch, quotaSwitch } from './thread';
  import { controls } from './controls.svelte';
  const app = useApp();
  const c = controls(app);
  // The usage panel supplies a thread. Host keeps only the quota watcher alive after it closes.
  let { threadId }: { threadId?: string } = $props();
  const id = $derived(threadId ?? c.fallback?.id ?? '');
  const s = $derived(app.shells.get(id));
  const view = $derived(app.detail?.id === id ? app.detail : null);
  const entries = $derived(view?.entries ?? []);
  const last = $derived(latest(entries));
  const online = $derived(app.status === 'open' && app.machine(s?.machineId)?.online !== false);
  const agents = $derived((agentsOn(app,s?.machineId) ?? []).filter(a=>a.installed && !a.problem && a.id!==s?.agentId && !app.isBot(a.id)));
  const state = $derived(s ? diagnose(s,entries,online) : []);
  let pick = $state('');
  let busy = $state(false);
  const allowed = $derived(online && s && view && !view.pending.length && canSwitch(s) && agents.some(a=>a.id===pick) && !busy);
  function close(){ if (threadId && app.spend.usageOf === threadId) app.spend.usageOf = null; }
  async function change(target: string, fork=false) {
    if (busy || !s || !online || !view || !canSwitch(s) || view.pending.length || !agents.some(a=>a.id===target)) return;
    const thread=id;
    busy=true;
    c.fallback=null;
    try {
      if (fork) await retryWith(app,thread,target);
      else if (await app.setAgent(thread,target)) app.say('Switched to '+app.agentName(target)+'. No message was resent.');
      if(threadId===thread)close();
    } finally { busy=false; }
  }
  $effect(()=>{
    const rule=c.fallback;
    if (threadId || !rule) return;
    if (rule.id!==app.sel || app.guest || !online || app.shells.get(rule.id)?.agentId!==rule.from) {
      c.fallback=null;
      return;
    }
    if (s && id===rule.id && view && !view.pending.length && !busy && quotaSwitch(s,entries,rule.from,rule.prior)) {
      if (agents.some(a=>a.id===rule.target)) void change(rule.target);
      else { c.fallback=null; app.warn('The fallback agent is unavailable.'); }
    }
  });
</script>
{#if threadId && s && !app.guest}
  <div class="checks">
    <section aria-live="polite">
      <b>{state[0]} · {app.agentName(s.agentId)}</b>
      <p>{state[1]}</p>
      <small>{app.machine(s.machineId)?.name} · {s.queued} queued · Updated {new Date(s.updatedAt).toLocaleString()}</small>
      {#if last?.resetsAt}<p>Quota resets {new Date(last.resetsAt).toLocaleString()}</p>{/if}
      {#if last?.steps.length}<p>{last.steps.length} recorded steps. Check for partial changes before retrying.</p>{/if}
      <button class="lk k" disabled={!online || busy || app.sel!==id} onclick={async()=>{busy=true;try{await app.showSelected(true)}finally{busy=false}}}>Refresh from computer</button>
    </section>
    <details><summary>Handoff preview</summary>
      <p>Recent messages shown below. The engine fits earlier history to the next agent’s context. Attachments stay in the thread. Image access depends on tools and model support.</p>
      {#each brief(entries) as row}
        <p><b>{row.role}</b> {row.text}<br/>{row.files?.join(' · ') ?? ''}</p>
      {/each}
    </details>
    <label>Continue with
      <select class="field" bind:value={pick}>
        <option value="">Choose another agent</option>
        {#each agents as a}<option value={a.id}>{a.name}</option>{/each}
      </select>
    </label>
    {#if !view || !canSwitch(s)}<p>Open this conversation and finish active or queued work before switching.</p>{/if}
    <div class="buttons">
      <button class="btn pri k" disabled={!allowed} onclick={()=>change(pick)}>Switch agent</button>
      {#if s.run==='failed' && app.has('forks') && last?.state==='failed'}
        <button class="btn out k" disabled={!allowed} onclick={()=>change(pick,true)}>Retry in a fork</button>
      {/if}
    </div>
    {#if c.fallback?.id===id}
      <button class="lk k" onclick={()=>c.fallback=null}>Cancel fallback to {app.agentName(c.fallback.target)}</button>
    {:else}
      <button class="lk k" disabled={!allowed} onclick={()=>{if(s && allowed){c.fallback={id,from:s.agentId,target:pick,prior:last?.id};close();app.say('Quota fallback armed for this open thread.')}}}>Switch once on the next quota failure</button>
    {/if}
    <small>Fallback lasts while this thread stays selected and connected. It changes the agent for your next message. Only “Retry in a fork” resends a request.</small>
  </div>
{/if}
<style>
 .checks{display:grid;gap:12px;margin-top:12px;font-size:14px;overflow-wrap:anywhere;line-height:1.5}
 .checks>*{min-width:0}
 section{background:linear-gradient(115deg,var(--color-acc-pale),transparent);border-radius:var(--radius-14);padding:14px}
 small{opacity:.8} summary{cursor:pointer;font-weight:600}
 p{margin:5px 0;white-space:pre-wrap} select{display:block;width:100%}
 .buttons{display:flex;gap:6px;flex-wrap:wrap}
 .lk{justify-self:start;white-space:normal;text-align:left}
</style>
