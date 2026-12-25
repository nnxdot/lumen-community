<script lang="ts">
  import Avatar from './Avatar.svelte';
  import type { Shared } from '../business/model';
  import type { Teams } from './session.svelte';
  import SectionArt from '../screens/settings/SectionArt.svelte';
  import Icon from '../ui/Icon.svelte';
  import jiraIcon from './jira.svg';
  import bitIcon from './bit.svg';
  import route from '../styles/assistant/art/route.svg';
  import agent from '../styles/assistant/art/agent.svg';
  import today from '../styles/assistant/art/today.svg';
  import review from '../styles/assistant/art/review.svg';
  let {t,room}:{t:Teams;room:Shared}=$props();
  const rules=$derived(room.rules);
  const page=$derived(t.page);
  const jira=$derived(page==='Jira');
  const service=$derived(jira?'jira':'bit');
  const ref=$derived(jira?'issue':'pr');
  let inviting=$state(false);
  let key=$state(''),label=$state(''),role=$state('member'),device=$state('');
  // svelte-ignore state_referenced_locally
  let item=$state(room.rules[t.page==='Jira'?'issue':'pr']);
  let linked=$state('');
  $effect(()=>{
    if(linked!==rules[ref]){
      linked=rules[ref];ticket='';summary='';comment='';confirm='';
    }
  });
  let comment=$state(''),ticket=$state(''),summary=$state(''),confirm=$state(''),testing=$state(false);
  const code=[
    ['merge','Reserve merges for people','Disable the Bitbucket agent merge action.'],
    ['comment','Allow Jira comments','Post comments on linked issues.'],
    ['review','Review comments first','Confirm the exact text before posting.']
  ] as const;
  type Rule=(typeof code[number])[0]|'device'|'personal'|'share'|'jira'|'bit'|'own';
  function toggle(k:Rule){
    void t.mutate({action:'policy',key:k,value:String(rules[k])});
  }
  function test(k:string){
    void t.mutate({action:'test',key:k},r=>{t.note='Policy test · '+r.issue});
  }
  function merge(){
    if(!rules.pr||!rules.bit||rules.merge)return;
    const request='Review Bitbucket pull request #'+rules.pr+' in the current repository and merge it only if checks and required approvals pass.';
    void t.mutate({action:'run',...t.runFields,merge:rules.pr,text:request},()=>{t.page='Thread'});
  }
  function external(read=false){
    t.note='';
    void t.perform(async()=>{
      const s=await t.request({action:read?'lookup':ticket?'confirm':jira?'comment':'prComment',key:read?rules[ref]:ticket||rules[ref],value:service,text:read?'':comment});
      if(read)summary=s.issue??'';
      else if(s.created)ticket=s.created;
      else{t.note=s.issue??'';ticket='';if(s.issue==='Comment posted')comment=''}
    });
  }
</script>
{#snippet hero(title:string,description:string,art:'integrations'|'policies'|'audit'|'devices'|'profile')}
  <div class="tm-hero"><div><small>{room.title} · {t.managed?'Organization':'Personal'}</small><h2>{title}</h2><p>{description}</p></div><SectionArt pane={art}/></div>
{/snippet}
{#snippet head(image:string,title:string,trial=false)}
  <div class="tm-heading"><img src={image} alt="" width="40" height="36"/><h3>{title}</h3>
    {#if trial}<button class="lk k" aria-expanded={testing} onclick={()=>testing=!testing}>Test a policy</button>{/if}
  </div>
{/snippet}
{#snippet switcher(k:Rule,title:string,desc:string)}
  <button class="tm-row k" role="switch" aria-checked={!!rules[k]} disabled={!t.manager||t.busy||!!t.enterprise&&(
    ['personal','merge','review'].includes(k)||k==='device'&&t.enterprise.devices||
    k==='share'&&!t.enterprise.guests||['comment','jira','bit'].includes(k)&&!t.enterprise.connectors)} onclick={()=>toggle(k)}>
    <span><b>{title}</b><small>{desc}</small></span><i class="tm-toggle"></i>
  </button>
{/snippet}
{#snippet tests()}
  {#if testing}
    <div class="tm-line">
      {#each [...(t.links?[['merge','Agent merge'],['comment','Jira comment']]:[]),...(!t.enterprise||room.choices?.localAllowed?[['run','Personal agent']]:[]),...(!t.enterprise||t.enterprise.guests?[['guest','Invite guest']]:[]),['unmanaged','Unmanaged device']] as testCase}
        <button disabled={t.busy} class="btn out k" onclick={()=>test(testCase[0])}>{testCase[1]}</button>
      {/each}
    </div>
    <p>Checks these rules only. Each test adds an audit event.</p>
  {/if}
{/snippet}
{#if page==='People'}
  <div class="tm-hero tm-banner">
    <div><small>{room.title}</small><h2>People</h2><p>Everyone here can read shared messages, including earlier ones.</p></div>
    <SectionArt pane="team"/>
  </div>
  <div class="tm-line tm-section">
    <h3>{room.people.length} {room.people.length===1?'person':'people'}</h3>
    {#if t.manager&&room.people.length>1&&room.people.length<24}<button class="btn out k tm-end" aria-expanded={inviting} onclick={()=>inviting=!inviting}><Icon name="plus" size={15}/>Add person</button>{/if}
  </div>
  <div class="tm-card">
    {#each room.people as p (p.id)}
      <div class="tm-row" class:tm-person-focus={t.focusPerson===p.id} tabindex="-1">
        <Avatar id={p.id} present={Date.now()-p.online<18000}/>
        <span><b>{p.label}{p.id===t.me?' · You':''}</b><small>{p.role==='owner'?'Owner':p.role==='admin'?'Administrator':p.role==='guest'?'Guest':'Member'} · {Date.now()-p.online<18000?'Online':'Offline'}</small>
          {#if t.focusPerson===p.id}<code>{p.id}</code>{/if}</span>
        {#if t.manager && p.role!=='owner' && p.id!==t.me && (p.role!=='admin'||room.role==='owner')}
          <button disabled={t.busy} class="lk k" onclick={()=>confirm===p.id?t.mutate({action:'remove',key:p.id}):confirm=p.id}>{confirm===p.id?'Confirm removal':'Remove'}</button>
        {/if}
      </div>
    {/each}
  </div>
  {#if t.manager&&(inviting||room.people.length===1)}
    <form class="tm-card tm-form" onsubmit={e=>{e.preventDefault();void t.mutate({action:'add',key:key.trim(),text:label.trim(),value:role},()=>{key='';label='';inviting=false})}}>
      <div class="tm-line"><img src={route} width="52" alt=""/><h3>Invite someone</h3></div>
      <p>Ask them to copy their Teams ID from Shared threads.</p>
      <label>Teams ID<input class="field" aria-label="Teams ID" placeholder="Paste their ID" required bind:value={key} /></label>
      <label>Display name<input class="field" aria-label="Display name" placeholder="Name in this thread" required maxlength="48" bind:value={label}/></label>
      {#if t.access}<select class="field" aria-label="Role" bind:value={role}><option value="member">Member</option>{#if rules.share}<option value="guest">Guest</option>{/if}{#if room.role==='owner'}<option value="admin">Administrator</option>{/if}</select>{/if}
      <div class="tm-line"><small>{role==='guest'?'Guests can chat without using agents.':role==='admin'?'Administrators can manage people and policies.':'Members can chat and use permitted agents.'}</small>
        <button disabled={t.busy} class="btn pri k"><Icon name="plus" size={15}/>Add to thread</button></div>
    </form>
  {/if}
  <details class="tm-card">
    <summary class="tm-row"><Icon name="settings" size={16}/><b>Thread details</b><Icon name="chevron-down" size={16}/></summary>
    {#if t.links}<p>Room ID <code>{room.id}</code></p>{/if}<p>Your ID <code>{t.me}</code></p>
    <div class="tm-line"><button class="btn out k denied" disabled={t.busy} onclick={async()=>{
    const owner=room.role==='owner';
    if(confirm!=='exit'){confirm='exit';return}
    if(await t.perform(async()=>{await t.request({action:owner?'delete':'remove',key:t.me})}))void t.home()
  }}>{confirm==='exit'?'Confirm · ':''}{room.role==='owner'?'Delete shared thread':'Leave thread'}</button></div></details>
{:else if page==='Policies' && t.access}
  {@render hero('Thread policies',t.enterprise?'Locked rules follow '+t.enterprise.name+' policy.':'Set permissions for this conversation.','policies')}
  <div class="tm-card">{@render head(agent,'Agent access',true)}{@render tests()}
    {#if room.choices?.localAllowed}
      {@render switcher('own','Allow personal agents','The sender reviews each reply before sharing.')}
    {:else if !t.enterprise}
      {@render switcher('personal','Allow personal agents','Members use their own subscription.')}
    {/if}
    {@render switcher('device','Require approved devices','Only enrolled sessions can start agent requests.')}
    {#if !t.enterprise||t.enterprise.guests}{@render switcher('share','Allow guests','Guests can chat. Turning this off removes them.')}{/if}
  </div>
  {#if t.links}
    <div class="tm-card">{@render head(review,'Code & issues')}
      {#each code as r}{@render switcher(r[0],r[1],r[2])}{/each}
    </div>
  {/if}
  <p class="tm-fine">Members approve tool requests in their own Teams sessions.</p>
{:else if page==='Audit log' && t.access}
  {@render hero('Audit log','See who did what and which rules applied.','audit')}
  <div class="tm-card tm-history">{@render head(today,'Activity')}
    {#each t.events as e (e.seq)}
      <details>
        <summary class="tm-row"><i class="tm-stamp"><Icon name={e.outcome==='Blocked'?'lock':'shield'} size={17}/></i>
          <span><b>{e.action}</b><small>{t.person(e.actor)} · {new Date(e.at).toLocaleString([],{month:'short',day:'numeric',hour:'2-digit',minute:'2-digit'})}</small></span>
          <b class:denied={e.outcome==='Blocked'||e.outcome==='Failed'} class="tm-status">{e.outcome}</b>
        </summary>
        <p>{new Date(e.at).toLocaleString()} · Event #{e.seq} · {e.target||room.title}</p><p>Actor <code>{e.actor}</code></p>
      </details>
    {:else}<p>No earlier events</p>{/each}
  </div>
  <div class="tm-line">
    {#if t.log}<button class="lk k" onclick={()=>t.log=undefined}>Latest</button>{/if}
    {#if t.events.length===30}<button class="lk k" onclick={()=>t.older(true)}>Older events</button>{/if}
  </div>
  <p class="tm-fine">Latest 500 events · Message text stays out of the log.</p>
{:else if page==='Devices' && (t.showDevices||t.access)}
  {@render hero('Managed devices','Enrollment applies to this sign-in on this computer. Signing out ends enrollment.','devices')}
  <div class="tm-card">
    {@render head(route,'Sign-in sessions')}
    {#if t.enterprise&&room.choices?.enroll}<p>Ask an organization administrator to approve this session in Settings → Account.</p>{/if}
    {#each room.devices as d (d.id)}
      <div class="tm-row"><i class="tm-stamp"><Icon name="monitor" size={18}/></i><span><b>{d.name}{d.mine?' · This device':''}</b><small>{t.person(d.person)} · {d.approved?'Enrolled':'Pending'}</small></span>
        {#if t.manager}
          {#if !t.enterprise && !d.approved && d.person!==t.me}<button class="lk k" disabled={t.busy} onclick={()=>t.mutate({action:'approve',key:d.id})}>Approve</button>{/if}
          <button class="lk k" disabled={t.busy} onclick={()=>t.mutate({action:'revoke',key:d.id})}>Revoke</button>
        {/if}
      </div>
    {/each}
    {#if !room.devices.some(d=>d.mine)&&room.role!=='guest'}
      <form class="tm-row" onsubmit={e=>{e.preventDefault();void t.mutate({action:'enroll',text:device.trim()})}}>
        <input class="field" required aria-label="Device name" placeholder="Device name" bind:value={device} maxlength="48"/>
        <button class="btn pri k" disabled={t.busy}>Enroll</button>
      </form>
    {/if}
  </div>
{:else if t.links&&(page==='Jira'||page==='Bitbucket')}
  {@render hero(page+' Cloud',jira?'Link an issue and review comments.':'Link a pull request and discuss changes.','integrations')}
  <div class="tm-card">
    {@render switcher(service,'Enable '+page,'Uses each member’s own connection.')}
    {#if t.manager}
      <form class="tm-row" onsubmit={e=>{e.preventDefault();void t.mutate({action:'link',key:ref,value:rules[ref],text:item.trim()},()=>{ticket='';summary=''})}}>
        <input class="field" aria-label={jira?'Issue key':'Pull request number'} placeholder={jira?'Issue key, e.g. ORB-142':'Pull request number'} bind:value={item}/>
        <button class="btn out k" disabled={t.busy||rules[ref]===item}>{item?'Link':'Unlink'}</button>
      </form>
    {/if}
    {#if rules[service] && rules[ref]}
      <div class="tm-row"><span><b>{jira?rules.issue:'PR #'+rules.pr}</b><small>{summary}</small></span>
        <button class="lk k" disabled={t.busy} onclick={()=>external(true)}>Load details</button>
      </div>
    {/if}
  </div>
  <p>Ask your relay operator to configure your {page} connection using the room and member IDs under People.</p>
  {#if rules[service] && rules[ref] && (!jira||rules.comment) && room.role!=='guest'}
    {#if !jira}
      <div class="tm-card tm-form">
        <h3>Review and merge</h3>
        {#if rules.merge||t.enterprise||!room.choices?.own}
          <p>Only people can merge. Request a review in the thread or merge in Bitbucket.</p>
        {:else}
          <p>Ask {t.name} in a fresh team session to merge PR #{rules.pr} after checks and approvals. The prompt and final reply will be shared.</p>
          <button class="btn out k" disabled={t.busy} onclick={()=>confirm===rules.pr?merge():confirm=rules.pr}>{confirm===rules.pr?'Confirm merge request':'Ask agent to merge'}</button>
        {/if}
        <button class="lk k" onclick={()=>{t.page='Thread';t.agent=false;t.draft=(t.draft?t.draft+'\n':'')+'Could you review Bitbucket PR #'+rules.pr+'? '}}>Draft review request</button>
      </div>
    {/if}
    <div class="tm-card tm-form"><h3>{ticket?'Review this comment':'Comment on '+page}</h3>
      <textarea class="field" rows="4" aria-label="Comment" readonly={!!ticket} bind:value={comment}></textarea>
      {#if ticket}<button class="lk k" onclick={()=>ticket=''}>Edit</button>{/if}
      <button class="btn pri k" disabled={t.busy||!comment.trim()} onclick={()=>external()}>{ticket?'Confirm and post':(!jira||rules.review)?'Review comment':'Post comment'}</button>
    </div>
  {/if}
{:else if t.links}
  {@render hero('Integrations','Connect the tools your team uses in shared threads.','integrations')}
  <div class="tm-card">
    {@render head(route,'Development')}
    {#each ['Jira','Bitbucket'] as name,i}
      {@const enabled=i?rules.bit:rules.jira}
      {#if t.manager||enabled}<div class="tm-row">
        <img alt="" width="24" height="24" src={i?bitIcon:jiraIcon}/>
        <span><b>{name} Cloud</b><small>{enabled?(i?rules.pr?'PR #'+rules.pr:'Link a pull request':rules.issue||'Link an issue'):'Off'}</small></span>
        <button class="lk k" onclick={()=>t.page=name}>{t.manager?'Manage':'View'}</button>
      </div>{/if}
    {/each}
  </div>
  {#if room.sources?.length}
    <div class="tm-card">{@render head(review,'Linked resources')}
      {#each room.sources as source}
        <div class="tm-row"><span><b>{source.source}</b><small>{source.label}</small><small>{new Date(source.updated).toLocaleString()}</small></span></div>
      {/each}
    </div>
  {/if}
  <div class="tm-card">{@render head(agent,'Identity & access')}
    <div class="tm-row"><Icon name="users" size={20}/><span><b>{t.identity?.state==='ready'?'Microsoft Entra ID':'Lumen accounts'}</b>
      <small>{t.identity?.state==='ready'?t.identity.organization+' · '+t.identity.team.name:room.people.length+' members'}</small></span>
      <button class="lk k" onclick={()=>t.page='People'}>Manage</button></div>
    {#if t.showDevices||t.manager}<div class="tm-row"><Icon name="monitor" size={20}/><span><b>Managed devices</b><small>{room.devices.filter(d=>d.approved).length} enrolled</small></span>
      <button class="lk k" onclick={()=>t.page='Devices'}>View</button></div>{/if}
  </div>
  <button class="btn out k" onclick={()=>t.page='Thread'}>Open thread <Icon name="arrow-right" size={14}/></button>
{/if}
