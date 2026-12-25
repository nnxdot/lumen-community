<script lang="ts">
  import type { Teams } from './session.svelte';
  import type { Shared } from '../business/model';
  import Icon from '../ui/Icon.svelte';
  import route from '../styles/assistant/art/route.svg';
  let {t,room}:{t:Teams;room:Shared}=$props();
  const ws=$derived(room.workspace);
  const run=$derived(room.localRun);
  const projects=$derived(t.app.projects.filter(p=>p.isGit && t.app.machine(p.machineId)?.self));
  let selected=$state(''),commit=$state(''),changing=$state(false);
  const current=$derived(projects.find(p=>p.id===t.project));
  const project=$derived(selected||current?.id||projects.find(p=>p.id===t.local?.projectId)?.id||projects[0]?.id);
  let review=$state<{id:string;revision:number;diff:string}>();
  function inspect(){
    void t.perform(async()=>{
      const result=await t.request({action:'inspect',project});
      if(!result.issue)throw Error('Could not check the commit.');
      commit=result.issue;
    });
  }
  function connect(){
    if(!commit||!project)return;
    const id=project;
    if(ws){
      if(ws.base!==commit)return;
      t.project=id;t.revision=ws.revision;t.page='Thread';t.error='';
    }else if(t.manager){
      void t.mutate({action:'pin',project:id,base:commit},()=>{
        t.project=id;t.revision=1;t.page='Thread';
      });
    }
  }
  function changes(){
    if(!run||!ws)return;
    const id=run.id, revision=ws.revision;
    void t.perform(async()=>{
      const result=await t.request({action:'changes',key:id});
      if(result.issue===undefined)throw Error('Could not review changes.');
      review={id,revision,diff:result.issue};
    });
  }
  function publish(){
    if(!ws||!review)return;
    void t.mutate({action:'patch',key:review.id,base:ws.base,before:review.revision,text:review.diff},()=>{
      review=undefined;t.note='Changes shared. Check the new revision before your next run.';
    });
  }
</script>

{#snippet diff(text:string)}
  <pre>{#each text.split('\n') as line}<span class:add={line.startsWith('+')&&!line.startsWith('+++ ')} class:remove={line.startsWith('-')&&!line.startsWith('--- ')}>{line}</span>{/each}</pre>
{/snippet}

<div class="tm-hero tm-banner">
  <div><small>{t.computer}</small>
    <h2>{ws?.name??'Share a project'}</h2>
    <p>{ws?'Revision '+ws.revision+' · '+ws.base.slice(0,12):'Start everyone at the same Git commit.'}</p></div>
  <img src={route} width="94" alt=""/>
</div>
{#if ws}
  <div class="tm-card tm-form">
    {#if t.connected && current && !changing}
      <div class="tm-line"><Icon name="git-branch" size={16}/><h3>Connected · {current.name}</h3>
        <button class="lk k tm-end" onclick={()=>changing=true}>Change copy</button>
      </div>
    {:else}<h3>Shared starting point</h3>{/if}
    <code>{ws.base}</code>
    {#if ws.patch}<p>Changes shared by {t.person(ws.author)}</p>{@render diff(ws.patch)}
    {:else}<p>No changes from the starting commit.</p>{/if}
  </div>
{/if}
{#if (ws||t.manager)&&(!t.connected||!current||changing)}
  <div class="tm-card tm-form">
    <h3>{ws?'Connect a local copy':'Choose a local project'}</h3>
    <p>Each person needs their own copy at the same commit. Runs use a fresh checkout with the shared changes. Uncommitted work stays behind.</p>
    {#if projects.length}
      <label>Git project<select class="field" disabled={t.busy} value={project} onchange={e=>{selected=e.currentTarget.value;commit=''}}>
        {#each projects as p}<option value={p.id}>{p.name}</option>{/each}
      </select></label>
      <small>{projects.find(p=>p.id===project)?.path}</small>
      {#if commit}
        <code>{commit}</code>
        <p>{ws?'Only connect if you trust the project and the shared changes above.':'This pins the name and commit for the lifetime of this room. Only changes you review and share go to the relay.'}</p>
        <button class="btn pri k" disabled={t.busy} onclick={connect}>{ws?'Connect revision '+ws.revision:'Pin project'}</button>
      {:else}<button class="btn out k" disabled={t.busy} onclick={inspect}><Icon name="git-branch" size={15}/>Check commit</button>{/if}
    {:else}<p>Add a local Git project to Lumen to connect it here.</p>{/if}
  </div>
{/if}
{#if run && ws && run.revision}
  <div class="tm-card tm-form">
    <div class="tm-line"><h3>Your latest run · Revision {run.revision}</h3>
      <button class="lk k tm-end" onclick={()=>t.app.openThread(run.id)}>Open agent session</button>
    </div>
    {#if run.revision!==ws.revision}
      <p>The project moved on. Your edits are still in the original session. Check the latest revision before starting again.</p>
    {:else if !run.busy}
      <p>Share the complete diff against the pinned commit. Stage new files first. Check for sensitive data before sharing.</p>
      <button class="btn out k" disabled={t.busy} onclick={changes}>Review changes</button>
      {#if review && review.id===run.id && review.revision===ws.revision}
        {#if review.diff}{@render diff(review.diff)}{:else}<p>Remove all shared changes and return to the pinned commit.</p>{/if}
        <button class="btn pri k" disabled={t.busy} onclick={publish}>Share changes</button>
      {/if}
    {/if}
  </div>
{/if}
<style>
  pre{font-size:12px;line-height:1.55;white-space:pre-wrap;overflow:auto;max-height:40vh;padding:9px 0;background:var(--color-g);border-radius:var(--radius-10);user-select:text}
  pre span{display:block;min-height:1lh;padding:0 12px}
  .add{color:var(--color-green);background:var(--color-greenbg)}
  .remove{color:var(--color-red);background:var(--color-redbg)}
</style>
