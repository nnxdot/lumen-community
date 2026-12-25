<script lang="ts">
  import {onMount} from 'svelte';
  import members from '../styles/assistant/art/agent.svg';
  import activity from '../styles/assistant/art/today.svg';
  import connections from '../styles/assistant/art/route.svg';
  import review from '../styles/assistant/art/review.svg';
  import {useApp} from '../state/context';
  import {valid, type TeamCall, type Snapshot, money} from '../business/model';
  import SectionArt from '../screens/settings/SectionArt.svelte';
  import Icon from '../ui/Icon.svelte';
  import './teams.css';

  let {since}:{since:number}=$props();
  const app=useApp();
  let expanded=$state(false), busy=$state(false), error=$state('');
  let snapshot=$state.raw<Snapshot>();
  let org=$derived(snapshot?.organization);
  let tab=$state('People'), offset=$state(0);
  let person=$state(''),label=$state(''),department=$state(''),confirm=$state('');
  let dedicated=$state(false), adding=$state(false);
  const modes=[
    ['hybrid','Hybrid','My agent and company drafts','users'],
    ['company','Company only','Isolated model drafts','shield'],
    ['personal','Personal only','Members’ own agents','user']
  ] as const;
  onMount(()=>{
    let current=true;
    app.engine.call('account.business',{since,command:{op:'teams',action:'list',managed:false}})
      .then(data=>{if(current&&data.dedicated)dedicated=true}).catch(()=>{});
    return ()=>{current=false};
  });
  const switches=[
    ['devices','Require approved sessions','Each computer sign-in needs approval for agent requests.'],
    ['guests','Allow guests','Turning this off removes guests across managed threads.'],
    ['connectors','Allow Jira and Bitbucket','Each thread also needs permission. Comments require confirmation.']
  ] as const;
  function actionName(action:string,target:string){
    if(action==='pause')return target==='true'?'Paused agent requests':'Resumed agent requests';
    if(action==='agentMode')return 'Changed agent access to '+target;
    const titles:Record<string,string>={assign:'Assigned or updated a seat',suspend:'Suspended a member',
      authorize:'Approved a device session',withdraw:'Withdrew session approval',setting:'Changed organization policy'};
    return titles[action]??action;
  }
  const limits=[
    ['personal_cap','Per person, cents'],['department_cap','Per department, cents'],['retention','Keep shared messages for this many days']
  ] as const;
  async function load(action:TeamCall['action']='organization',key='',value='',text='',page=offset){
    if(busy)return;
    busy=true;error='';confirm='';
    try{
      const command:TeamCall={op:'teams',managed:true,action,key,value,text,before:page,parent:org?.revision??0};
      const out=await app.engine.call('account.business',{since,command});
      if(!valid(out,command,snapshot?.me??''))throw Error('Organization response changed.');
      snapshot=out;offset=page;
      if(action==='assign'){person='';label='';department='';adding=false}
    }catch(e){
      snapshot=undefined;
      error=e instanceof Error?e.message:'Check organization sign-in in Teams and try again.';
    }finally{busy=false}
  }
</script>

{#if dedicated}
<section class="tm-root org-panel" aria-label="Organization settings">
  <button class="tm-row k org-head" aria-expanded={expanded} onclick={()=>{expanded=!expanded;if(expanded)void load()}}>
    <i class="tm-stamp"><Icon name="shield" size={19}/></i><span><b>Organization</b><small>{org?.admin?'Manage access and activity':'Your workplace access'}</small></span>
    <Icon name={expanded?'chevron-down':'chevron-right'}/>
  </button>
  {#if expanded}
    <div class="org-body">
      <div class="tm-hero tm-banner">
        <div><small>{org?.admin?'Administrator':'Membership'}</small><h2>{org?.name??'Managed access'}</h2>
          {#if org?.admin}<p>{org.used} of {org.seats} seats · {org.paused?'Agent requests paused':'Agent requests enabled'}</p>{/if}
        </div><SectionArt pane="organization"/>
      </div>
      <div class="tm-line org-toolbar">
        <button class="btn out k" disabled={busy} onclick={()=>load()}><Icon name="refresh-cw" size={14}/>Refresh</button>
        {#if org?.admin}
          <button class="btn k tm-end" class:pri={org.paused} disabled={busy} onclick={()=>load('pause','',String(!org?.paused))}>{org.paused?'Resume agents':'Pause agents'}</button>
        {/if}
      </div>
      {#if error}<p role="alert">{error}</p>{/if}
      {#if snapshot?.challenge}
        <p>Use this code in your workplace sign-in portal within five minutes. Refresh after verification.</p>
        <code>{snapshot.challenge}</code>
      {:else if snapshot?.seatRequired}
        <p>Ask an administrator to assign a seat to your Teams ID.</p><code>{snapshot.me}</code>
      {:else if org?.admin}
        <nav aria-label="Organization views">
          {#each ['People','Devices','Policies','Audit log'] as name}
            <button class="k" aria-pressed={tab===name} onclick={()=>{tab=name;confirm=''}}>{name}</button>
          {/each}
        </nav>
        {#if tab==='People'}
          <div class="tm-card">
            <div class="tm-heading"><img src={members} alt="" width="42" height="36"/><h3>People</h3>
              {#if org.used<org.seats}<button class="btn out k" onclick={()=>adding=!adding}><Icon name="plus" size={14}/>Assign seat</button>{/if}
            </div>
            {#each org.people as p (p.id)}
              <div class="tm-row">
                <span class="tm-avatar">{p.label.slice(0,1).toUpperCase()}</span>
                <span><b>{p.label}</b><small>{p.department} · {p.admin?'Administrator':!p.provisioned?'Directory disabled':p.enabled?'Active':'Suspended'} · {money(p.cost)} reserved</small>
                <button class="org-edit k" onclick={()=>{adding=true;person=p.id;label=p.label;department=p.department}}>Edit seat</button></span>
                {#if !p.admin && p.enabled}
                  <button class="lk k" disabled={busy} onclick={()=>confirm===p.id?load('suspend',p.id):confirm=p.id}>{confirm===p.id?'Confirm':'Suspend'}</button>
                {/if}
              </div>
            {/each}
            <div class="tm-line">
              {#if offset}<button class="lk k" disabled={busy} onclick={()=>load('organization','','','',offset-80)}>Previous</button>{/if}
              {#if org.people.length===80}<button class="lk k" disabled={busy} onclick={()=>load('organization','','','',offset+80)}>Next</button>{/if}
            </div>
          </div>
          {#if adding}<form class="tm-card tm-form" onsubmit={e=>{e.preventDefault();void load('assign',person.trim(),department.trim(),label.trim())}}>
            <h3>Assign or update a seat</h3>
            <input class="field" required placeholder="Teams ID" aria-label="Member ID" bind:value={person}/>
            <input class="field" required maxlength="48" placeholder="Display name" aria-label="Member name" bind:value={label}/>
            <input class="field" required maxlength="48" placeholder="Department" aria-label="Department" bind:value={department}/>
            <div class="tm-line"><button class="btn out k" type="button" onclick={()=>{adding=false;person='';label='';department=''}}>Cancel</button>
              <button class="btn pri k tm-end" disabled={busy}>Save seat</button></div>
          </form>{/if}
        {:else if tab==='Devices'}
          <div class="tm-card">
            <div class="tm-heading"><img src={connections} alt="" width="42" height="36"/><h3>Session approvals</h3></div>
            <p>Verify the member and computer independently before approval. Approval applies to this sign-in and thread.</p>
            {#each org.devicesList as device (device.id)}
              <div class="tm-row">
                <i class="tm-stamp"><Icon name="monitor" size={18}/></i><span><b>{device.name}</b><small>{device.room} · {device.person}</small><small>{device.approved?'Approved':'Pending'}</small></span>
                <button class="lk k" disabled={busy} onclick={()=>confirm===device.id?load(device.approved?'withdraw':'authorize',device.id):confirm=device.id}>
                  {confirm===device.id?'Confirm':device.approved?'Withdraw':'Approve'}
                </button>
              </div>
            {:else}<p>No sessions on this page.</p>{/each}
            <div class="tm-line">
              {#if offset}<button class="lk k" disabled={busy} onclick={()=>load('organization','','','',offset-80)}>Previous</button>{/if}
              {#if org.devicesList.length===40}<button class="lk k" disabled={busy} onclick={()=>load('organization','','','',offset+80)}>Next</button>{/if}
            </div>
          </div>
        {:else if tab==='Policies'}
          <div class="tm-card">
            <div class="tm-heading"><img src={members} alt="" width="42" height="36"/><h3>Agent access</h3></div>
            <div class="tm-options">
              {#each modes as [value,name,detail,icon]}
                <button class="k" aria-pressed={org.agentMode===value} disabled={busy||!org.agentMode} onclick={()=>load('agentMode','',value)}>
                  <Icon name={icon} size={17}/><b>{name}</b><small>{detail}</small>
                </button>
              {/each}
            </div>
            <p>Personal agents can use private context and local tools. The sender reviews replies before sharing. Company drafts use an isolated model.</p>
          </div>
          <div class="tm-card">
            <div class="tm-heading"><img src={review} alt="" width="42" height="36"/><h3>Workspace rules</h3></div>
            {#each switches as [key,title,description]}
              <button class="tm-row k" role="switch" aria-checked={org[key]} disabled={busy}
                onclick={()=>key==='guests'&&org?.guests&&confirm!==key?confirm=key:load('setting',key,org?.[key]?'0':'1')}>
                <span><b>{confirm===key?'Confirm removing all guests':title}</b><small>{description}</small></span><i class="tm-toggle"></i>
              </button>
            {/each}
          </div>

          <div class="tm-card">
            <div class="tm-heading"><img src={activity} alt="" width="42" height="36"/><h3>{org.agentMode==='personal'?'Message retention':'Allowances and retention'}</h3></div>
            {#if org.agentMode!=='personal'}<p>Company drafts reserve a fixed rate per request over 30 days. Zero blocks drafts. Personal usage stays on the sender’s subscription.</p>{/if}
            {#each limits.filter(([key])=>org?.agentMode!=='personal'||key==='retention') as [key,title]}
              <form class="tm-row" onsubmit={e=>{e.preventDefault();void load('setting',key,String(new FormData(e.currentTarget).get('amount')))}} >
                <span>{title}</span><input class="field amount" name="amount" aria-label={title} required type="number" min={key==='retention'?1:0} max={key==='retention'?3650:100000000} value={org[key]}/>
                <button class="lk k" disabled={busy}>Save</button>
              </form>
            {/each}
          </div>
        {:else}
          <div class="tm-card">
            <div class="tm-heading"><img src={activity} alt="" width="42" height="36"/><h3>Latest activity</h3></div>
            {#each org.events as item (item.seq)}
              <details><summary class="tm-row"><i class="tm-stamp"><Icon name="shield" size={16}/></i><span><b>{actionName(item.action,item.target)}</b><small>{new Date(item.at).toLocaleString()} · {item.outcome}</small></span><Icon name="chevron-down" size={14}/></summary>
                <p>{item.actor} · {item.target} {item.room}</p>
              </details>
            {:else}<p>No events yet.</p>{/each}
          </div>
        {/if}
      {:else if org}<p>Contact your administrator to change organization policies.</p>
      {:else if snapshot}<p>This relay has no dedicated organization configured.</p>{/if}
    </div>
  {/if}
</section>
{/if}
<style>
  .org-panel{flex:none;border:var(--tm-hair);border-radius:var(--radius-14);margin-block:12px;overflow-wrap:anywhere}
  .org-body{padding:12px;min-width:0}
  .org-toolbar{margin-top:12px}
  .org-edit{color:var(--color-acc-tx);font-size:12px;font-weight:600;margin-top:4px}
  .org-head:hover{background:var(--tm-tint)}
  .org-head{border-radius:var(--radius-14)}
  .org-body nav{margin-top:14px;padding:6px 0}
  .org-body .amount{max-width:90px}
  .org-body code{user-select:all}
  .org-body .tm-form{grid-template-columns:minmax(0,1fr)}
  .org-body .tm-row{overflow-wrap:anywhere}
  @container team (max-width:380px){
    .org-body .tm-row{flex-wrap:wrap}
    .org-body .tm-row span{min-width:90px}
    .org-body .tm-row .amount{max-width:80px}
  }
</style>
