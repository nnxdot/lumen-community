<script lang="ts">
  import PickRow, { type Pick } from './PickRow.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import { useApp } from '../../state/context';
  import { setSettings } from '../../state/settings';
  import type { Agent } from '../../protocol/types';
  let {agent}:{agent:Agent}=$props();
  const app=useApp();
  const current=$derived(app.settings?.utilityModels?.[agent.id]??'');
  let editing=$state(false);
  let local=$state('');
  const onDevice=$derived(current.startsWith('@local:'));
  const draftsCommits = $derived(editing || onDevice || ['codex', 'claude'].includes(agent.id.split('~')[0]));
  const valid=$derived(/^[a-zA-Z0-9][a-zA-Z0-9_:.+/-]{0,159}$/.test(local)&&!local.toLowerCase().includes('cloud'));
  const chosen = $derived(editing || onDevice ? '@local' : current);
  const options = $derived.by((): Pick[] => {
    const names = new Set<string>();
    const duplicate = new Set<string>();
    for (const m of agent.models) {
      if (names.has(m.name)) duplicate.add(m.name);
      names.add(m.name);
    }
    const models = new Map(agent.models.map(m => [m.id, m.name]));
    models.delete('');
    models.delete('@local');
    return [
      { id:'', label:'Automatic', icon:'zap' },
      { id:'@local', label:'Local · Ollama', icon:'monitor' },
      ...Array.from(models, ([id, label]) => ({id, label, sub:duplicate.has(label) ? id : undefined})),
    ];
  });
  const value = $derived(options.find(o => o.id === chosen)?.label ?? chosen);
  function choose(choice:string){
    editing=choice==='@local';
    if(editing){local=onDevice?current.slice(7):'';return}
    void setSettings(app,{utilityModels:{[agent.id]:choice}});
  }
</script>
<h4 class="hd">Utility model</h4>
<div class="card utility prefs-card">
  <PickRow label={agent.name} menuLabel="Utility model" rowCls="agent-pref utility-picker"
    {options} {chosen} {value} onPick={choose}>
    {#snippet labelIcon()}<AgentPic agentId={agent.id} size={17} />{/snippet}
  </PickRow>
  <p>{draftsCommits ? 'Generates thread titles and drafts commit messages.' : 'Generates thread titles.'} Your conversation model stays the same.</p>
  {#if editing || onDevice}
    <p>Use a model installed on {app.machineName?.trim() || 'the connected computer'}. If Ollama is unavailable, Lumen skips the task and keeps your data local.</p>
    {#if editing}
      <label>Model <input placeholder="qwen3:0.6b" bind:value={local} maxlength="160" autocapitalize="none" /></label>
      <button class="lk k" disabled={!valid} onclick={()=>choose('@local:'+local)}>Save local model</button>
      <button class="lk k" onclick={()=>editing=false}>Cancel</button>
    {:else}
      <button class="lk k" onclick={()=>choose('@local')}>{current.slice(7)} · Edit</button>
    {/if}
  {/if}
</div>
<style>
  :global(.sett .thread-prefs) .utility.prefs-card {padding:0 14px 14px;font-size:13px;overflow-wrap:anywhere}
  label {display:flex;align-items:center;justify-content:space-between;gap:10px}
  input {min-width:0;max-width:65%;background:var(--color-hov);color:var(--color-tx);border-radius:var(--radius-8);padding:8px}
  .utility > p:first-of-type {margin-top:0}
  p {margin:8px 0 0;color:var(--color-m1);line-height:1.5}
  button.lk {margin:8px 12px 0 0;min-height:34px;max-width:100%;overflow-wrap:anywhere;color:var(--color-acc-tx)}
  @media (pointer:coarse) { button.lk,input {min-height:44px} }
</style>
