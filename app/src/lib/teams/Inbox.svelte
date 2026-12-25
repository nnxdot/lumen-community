<script lang="ts">
  import {useApp} from '../state/context';
  import {accountOf} from '../account/account.svelte';
  import {openTeams,canOpenTeams,NEW_TEAMS} from './route.svelte';
  import Icon from '../ui/Icon.svelte';

  const app=useApp();
  const account=accountOf(app);

  let mentions=$state(0);
  let expanded=$state(false);
  const local=$derived([...app.shells.values()].filter(t=>!t.sideOf&&!t.archived&&app.machine(t.machineId)?.self&&!app.isBot(t.agentId)));
  $effect(()=>{
    const profile=account.s?.signedIn;
    const since=profile?.since;
    const managed=profile?.business===true;
    mentions=0;expanded=false;
    if(!since||!canOpenTeams(app))return;
    let gone=false,reading=false;
    async function poll(){
      if(gone||reading||!since||document.hidden)return;
      reading=true;
      try{
        let count=0;
        for(const org of managed?[false,true]:[false]){
          if(org){
            const state=await app.engine.call('account.business',{since,command:{op:'identity',action:'status'}});
            if(gone||!['off','ready'].includes(state.identity?.state??''))break;
          }
          const data=await app.engine.call('account.business',{since,command:{op:'teams',managed:org,action:'list'}});
          count+=data.rooms?.reduce((n,r)=>n+r.mentions,0)??0;
          if(!gone)mentions=count;
        }
      }catch{/* A signed-out workspace, expired SSO or older relay offers no indicator. */}
      finally{reading=false}
    }
    void poll();
    const timer=setInterval(poll,45000);
    return ()=>{gone=true;clearInterval(timer)};
  });
  function choose(id:string){
    expanded=false;openTeams(app,id);app.openThread(id);
  }
</script>
{#if mentions>0}
  <div class="tm-inbox">
    <button class="lk k" aria-expanded={expanded} onclick={()=>expanded=!expanded}><Icon name="users" size={15}/>Teams · {mentions} {mentions===1?'mention':'mentions'}</button>
    {#if expanded}
      <p>Choose your local agent thread</p>
      {#each local as item (item.id)}
        <button class="lk k ell" onclick={()=>choose(item.id)}>{app.agentName(item.agentId)} · {item.title}</button>
      {:else}
        <button class="lk k" onclick={()=>{app.startNew();openTeams(app,NEW_TEAMS)}}>Open shared threads</button>
      {/each}
    {/if}
  </div>
{/if}
<style>
.tm-inbox{margin:4px 12px;max-height:160px;overflow:auto;flex:none}
.tm-inbox .lk{max-width:100%}
.tm-inbox p{font-size:12px;color:var(--color-m1)}
</style>
