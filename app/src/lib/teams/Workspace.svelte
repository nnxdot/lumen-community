<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { accountOf } from '../account/account.svelte';
  import { useApp } from '../state/context';
  import { openLink } from '../state/link';
  import SectionArt from '../screens/settings/SectionArt.svelte';
  import ListToggle from '../screens/bar/ListToggle.svelte';
  import { inColumn } from '../screens/side/split.svelte';
  import { dragRegion } from '../shell/window.svelte';
  import Composer from '../screens/Composer.svelte';
  import Icon from '../ui/Icon.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import { sharedSession, forgetSession } from './session.svelte';
  import Project from './Project.svelte';
  import Avatar from './Avatar.svelte';
  import { mentions } from './mentions';
  import Admin from './Admin.svelte';
  import './teams.css';

  let {id,close,fold=false,headless=false}:{id:string;close:()=>void;fold?:boolean;headless?:boolean}=$props();
  const column=inColumn();
  const app=useApp();
  const account=accountOf(app);
  // svelte-ignore state_referenced_locally
  const since=account.s?.signedIn?.since;
  // svelte-ignore state_referenced_locally
  const t=sharedSession(app,id,since??0);
  const signed=$derived(account.s?.signedIn);
  const eligible=$derived(since && since===signed?.since && account.s?.builtIn);
  const room=$derived(eligible ? t.data : undefined);
  const thread=$derived(t.page==='Thread');
  const pages=$derived(['Thread',...(t.links?['Integrations']:[]),...(t.access?['Policies','Audit log']:[]),...(!t.links&&t.showDevices?['Devices']:[])]);
  let creating=$state(false),reviewing=$state(false);
  const notice=$derived(t.mode==='company'?'Only your prompt and any quote go to the company model. Review before posting.':
    t.agent?(t.enterprise?'Your prompt is shared. Review the reply before posting.':'Everyone sees your prompt and final reply. Your agent starts with recent room messages.'):'');
  let label=$state(''),title=$state(''),tagging=$state(false);
  let feed=$state<HTMLElement>();
  let last=0;
  const quoted=$derived(t.posts.find(p=>p.seq===t.reply));
  function showPerson(id:string){
    t.focusPerson=id;t.page='People';
    void tick().then(()=>document.querySelector<HTMLElement>('.tm-person-focus')?.focus());
  }
  const time=(at:number)=>new Date(at).toLocaleTimeString([],{hour:'2-digit',minute:'2-digit'});
  onMount(()=>{
    if(eligible){if(t.room)void t.poll();else void t.home(t.managed);}
    const timer=setInterval(()=>{if(eligible) void t.poll()},4000);
    return ()=>clearInterval(timer);
  });
  $effect(()=>{
    const node=feed, seq=t.posts.at(-1)?.seq??0;
    if(!node){last=0;return}
    if(seq!==last){
      const follow=!last||node.scrollHeight-node.clientHeight-node.scrollTop<90 || t.posts.at(-1)?.actor===t.me;
      last=seq;
      if(follow)void tick().then(()=>node.scrollTop=node.scrollHeight);
    }
  });
  function create(){
    void t.perform(async()=>{
      const result=await t.request({action:'create',text:title.trim(),value:label.trim()||signed!.login});
      if(result.created){creating=false;title='';await t.open(result.created)}
    });
  }
  function pick(person:string){
    tagging=false;
    t.mention(person);
    void tick().then(()=>feed?.closest('.tm-root')?.querySelector('textarea')?.focus());
  }
</script>

<div class="tm-root tm-work" class:tm-headless={headless}>
  <header class="tm-top" data-tauri-drag-region={dragRegion}>
    {#if !column&&!headless&&(app.layout==='computer'||fold)}
      <ListToggle {fold}/>
    {:else if !fold&&app.layout!=='computer'&&!room}
      <button class="ib k" aria-label="Back" onclick={()=>app.back()}><Icon name="chevron-left" size={19}/></button>
    {/if}
    {#if eligible && t.room}<button class="ib k" aria-label="All shared threads" disabled={t.busy} onclick={()=>t.home()}><Icon name="arrow-left"/></button>{/if}
    <b class="ell" data-tauri-drag-region={dragRegion}>{room?.title ?? 'Lumen Teams'}</b>
    {#if room}
      <button class="lk k" aria-label="People" onclick={()=>{t.focusPerson='';t.page='People'}}><Icon name="users" size={15}/>{room.people.length}</button>
    {/if}
    <button class="lk k" onclick={()=>{forgetSession(app);close()}}>{t.isNew?'Back to draft':'Private thread'} <Icon name="arrow-right" size={14}/></button>
  </header>
  {#if !eligible}
    <p class="tm-info">Sign in to Lumen in Settings → Account, then reopen Teams on this computer.</p>
  {:else}
    {#if room && (pages.length>1||!thread)}
      <nav aria-label="Team views">
        {#each pages as page}
          <button class="k" aria-pressed={t.page===page} onclick={()=>{t.page=page;t.note='';t.error='';t.log=undefined}}>{page}</button>
        {/each}
      </nav>
    {/if}
    {#if t.error}<div class="tm-info tm-error" role="alert">{t.error}</div>{/if}
    {#if t.note}<div class="tm-info" role="status">{t.note}</div>{/if}
    {#if !room}
      <div class="tm-scroll"><div class="tm-width tm-home">
        <div class="tm-hero tm-banner"><div>
          {#if t.managed}<small>{t.enterprise?.name??'Organization'}</small>{/if}<h2>Shared threads</h2>
          <p>{t.managed?'Work together in your organization.':'Chat with friends and bring your own agent.'}</p>
        </div><SectionArt pane="team"/></div>
        <div class="tm-line">
          {#if !t.dedicated&&t.business}<button class="btn k" class:pri={!t.managed} disabled={t.busy} onclick={()=>t.home(false)}>Personal</button>{/if}
          {#if !t.dedicated&&signed?.business}<button class="btn k" class:pri={t.managed} disabled={t.busy} onclick={()=>t.home(true)}>Organization</button>{/if}
          <button class="ib k tm-end" aria-label="Refresh threads" disabled={t.busy} onclick={()=>t.home()}><Icon name="refresh-cw" size={16}/></button>
          {#if t.rooms?.length}<button class="btn pri k" onclick={()=>creating=!creating}><Icon name="plus" size={15}/>New thread</button>{/if}
        </div>
        {#if t.managed && t.identity?.state==='required'}
          <div class="tm-card"><h3>{t.identity.organization}</h3><button class="btn pri k" disabled={t.busy} onclick={()=>t.perform(()=>t.identityStep('start'))}>Sign in with Microsoft</button></div>
        {:else if t.managed && t.identity?.state==='pending'}
          <div class="tm-card"><h3>{t.identity.organization} · {t.identity.code}</h3>
            <button class="lk k" onclick={()=>openLink('https://microsoft.com/devicelogin')}>Open Microsoft</button>
            <button disabled={t.busy} class="btn pri k" onclick={()=>t.perform(()=>t.identityStep('poll'))}>Check sign-in</button>
          </div>
        {:else if t.seatRequired}
          <p>Ask an organization administrator for a seat. Your Teams ID is <code>{t.me}</code>.</p>
        {:else if t.challenge}
          <p>Enter this code in your company sign-in portal within five minutes, then select Refresh.</p><code>{t.challenge}</code>
        {:else if t.rooms}
          {#if !t.rooms.length||creating}
            <form class="tm-card tm-form" onsubmit={e=>{e.preventDefault();create()}}>
              <h3>{t.rooms.length?'New thread':'Start a shared thread'}</h3>
              <label>Thread name<input class="field" aria-label="New shared thread" placeholder="Website redesign" required bind:value={title} maxlength="80"/></label>
              <label>Display name<input class="field" aria-label="Your display name" placeholder={signed?.login} bind:value={label} maxlength="48"/></label>
              <div class="tm-line"><small>Invite people after creating the thread.</small><button class="btn pri k tm-end" disabled={!title.trim()||t.busy}>Create</button></div>
            </form>
          {/if}
          {#if t.rooms.length}
            <div class="tm-card">
              {#each t.rooms as r (r.id)}
                <button class="tm-row k" disabled={t.busy} onclick={()=>t.perform(()=>t.open(r.id))}>
                  <i class="tm-stamp"><Icon name="messages-square" size={19}/></i>
                  <span><b>{r.title}</b><small>{new Date(r.updated).toLocaleString()}</small></span>
                  {#if r.mentions}<b class="tm-status">@ {r.mentions}</b>{/if}<Icon name="chevron-right" size={14}/>
                </button>
              {/each}
            </div>
          {/if}
          <div class="tm-card tm-row">
            <span><b>Your Teams ID</b><small>Share this with someone inviting you.</small><code>{t.me}</code></span>
            <button class="btn out k" onclick={()=>navigator.clipboard.writeText(t.me).then(()=>t.note='Copied Teams ID',()=>t.error='Select the ID to copy it.')}>Copy</button>
          </div>
          <p class="tm-fine">Everyone added can see the history. The relay stores shared messages.</p>
          {#if t.identity?.state==='ready'}<button class="lk k" onclick={()=>t.perform(async()=>{t.rooms=undefined;await t.identityStep('signout')})}>Sign out of {t.identity.organization}</button>{/if}
        {:else if t.busy}<p role="status">Loading shared threads…</p>{/if}
      </div></div>
    {:else if thread}
      {#if room.choices?.own && room.workspaceSupport && (room.workspace || t.manager || t.agent)}
        <div class="tm-links tm-project">
          {#if room.workspace || t.manager}
            <button class="k tm-project-link" onclick={()=>t.page='Project'}>
              <Icon name="git-branch" size={15}/>
              <span class="ell">{room.workspace?room.workspace.name+' · r'+room.workspace.revision+(t.connected?' · '+t.computer:' · Connect'):'Share a project'}</span>
              <Icon name="chevron-right" size={13}/>
            </button>
          {/if}
          {#if t.agent&&!room.workspace}<small>{t.computer} · No project</small>{/if}
        </div>
      {/if}
      {#if t.links&&((room.rules.jira&&room.rules.issue)||(room.rules.bit&&room.rules.pr))}
      <div class="tm-links">
        {#if room.rules.jira && room.rules.issue}<button class="btn out k" onclick={()=>t.page='Jira'}>{room.rules.issue}</button>{/if}
        {#if room.rules.bit && room.rules.pr}<button class="btn out k" onclick={()=>t.page='Bitbucket'}><Icon name="git-pull-request" size={14}/>PR #{room.rules.pr}</button>{/if}
      </div>
      {/if}
      {#if room.choices?.enroll}
        <button class="tm-approval k" onclick={()=>t.page='Devices'}><Icon name="shield" size={16}/>{room.devices.some(d=>d.mine)?'Waiting for device approval':'Enroll this device to use agents'}<Icon name="chevron-right" size={15}/></button>
      {/if}
      <div class="tm-scroll" bind:this={feed}>
        <div class="tm-width tm-messages" aria-live="polite">
          {#if t.more}<button class="lk k" disabled={t.busy} onclick={()=>t.older(false)}>Earlier messages</button>{/if}
          {#if !t.posts.length}
            <div class="tm-welcome"><SectionArt pane="team"/><h2>Start the conversation</h2>
              <p>{room.people.length===1?'Invite someone to join '+room.title+'.':'Say hello or mention a teammate.'}</p>
              {#if t.manager}<button class="btn out k" onclick={()=>t.page='People'}><Icon name="users"/>Add a teammate</button>{/if}
            </div>
          {/if}
          {#each t.posts as p (p.seq)}
            <article class:mine={p.actor===t.me&&!p.agent}>
              {#if p.agent}<AgentIcon agentId={p.agent} size={19}/>{:else}<Avatar id={p.actor}/>{/if}
              <div class="tm-content"><div class="tm-author"><b>{p.agent ? app.agentName(p.agent)+' · '+t.person(p.actor)+'’s agent' : t.person(p.actor)+(p.actor===t.me?' · You':'')}</b><small>{time(p.at)}</small></div>
                {#if p.parent&&!p.agent}<small class="ell">{t.posts.find(v=>v.seq===p.parent)?.text.slice(0,90)??'Earlier message'}</small>{/if}
                <div class="tm-bubble" class:answer={p.agent} class:tagged={p.mention===t.me}>
                  <button class="tm-reply-hit" aria-label={'Reply to '+t.person(p.actor)+', '+p.text} onclick={()=>t.reply=p.seq}></button>
                  {#each p.agent?p.text.split(/(\*\*[^*\n]+\*\*|`[^`\n]+`)/g):[p.text] as part,i}{#if i%2===0}{#each mentions(part,room.people,p.mention) as token}{#if token.id}<button class="tm-mention" class:direct={token.id===t.me} onclick={()=>showPerson(token.id!)}>{token.text}</button>{:else}{token.text}{/if}{/each}{:else if part.startsWith('`')}<code>{part.slice(1,-1)}</code>{:else}<strong>{part.slice(2,-2)}</strong>{/if}{/each}
                </div>
              </div>
            </article>
          {/each}
          {#each room.running as person}<small>{t.person(person)}’s agent is working…</small>{/each}
        </div>
      </div>
      <div class="cwrap">
        {#if t.review}
          {#key t.review.key}
            <div class="tm-review">
              <button class="tm-row k" aria-expanded={reviewing} onclick={()=>reviewing=!reviewing}>
                <AgentIcon agentId={t.review.agent} size={18}/><b>Review agent reply</b><small>Only you</small><Icon name={reviewing?'chevron-down':'chevron-right'} size={15}/>
              </button>
              {#if reviewing}
                <div class="tm-review-text">{t.review.text}</div>
                <div class="tm-line"><button class="btn out k" disabled={t.busy} onclick={()=>{t.shareReview(false);reviewing=false}}>Discard</button>
                  <button class="btn pri k tm-end" disabled={t.busy} onclick={()=>{t.shareReview(true);reviewing=false}}>Share reply</button></div>
              {/if}
            </div>
          {/key}
        {/if}
        {#if room.localRun?.busy&&room.choices?.own}
          <button class="btn out k" onclick={()=>app.openThread(room.localRun!.id)}>View agent progress and approvals</button>
        {/if}
        <div class="tm-compose">
        {#if quoted}
          <button class="tm-quote k" aria-label="Cancel reply" onclick={()=>t.reply=0}>
            <span><b>Replying to {t.person(quoted.actor)}</b><span class="ell">{quoted.text}</span></span>
            <Icon name="x" size={15}/>
          </button>
        {/if}
        {#if tagging || /(^|\s)@\S*$/.test(t.draft)}
          <div class="tm-tags">{#each room.people.filter(p=>p.id!==t.me) as p}<button class="lk k" onclick={()=>pick(p.id)}>@{p.label} · {p.id.slice(0,6)}</button>{:else}<button class="lk k" onclick={()=>t.page='People'}>Add a teammate</button>{/each}</div>
        {/if}
        <div class="tm-mode">
          {#if room.choices?.own||room.choices?.company||!t.allowed}
            <button class="k" aria-pressed={t.mode==='chat'} disabled={t.busy} onclick={()=>t.mode='chat'}><Icon name="message-square" size={14}/>Chat</button>
            {#if room.choices?.own}<button class="k" aria-label="My agent" aria-pressed={t.agent} disabled={t.busy} onclick={()=>t.mode='agent'}><AgentIcon agentId={t.choice?.agentId} size={14}/>My agent</button>{/if}
            {#if room.choices?.company}<button class="k" aria-pressed={t.mode==='company'} disabled={t.busy} onclick={()=>t.mode='company'}>Company draft</button>{/if}
          {/if}
          {#if room.people.length>1}<button class="k tm-end" aria-label="@ Mention" aria-expanded={tagging} onclick={()=>tagging=!tagging}>@ <span>Mention</span></button>{/if}
        </div>
        {#if !t.allowed}<small class="tm-caution">Access changed. Select Chat to send to people.</small>
        {:else if notice}<small class="tm-caution"><Icon name="shield" size={13}/>{notice}</small>{/if}
        <Composer {id} team={t} />
        </div>
      </div>
    {:else}
      <div class="tm-scroll"><div class="tm-width">{#key t.page}{#if t.page==='Project'}<Project {t} {room}/>{:else}<Admin {t} {room}/>{/if}{/key}</div></div>
    {/if}
  {/if}
</div>
