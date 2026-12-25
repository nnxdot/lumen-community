<script lang="ts">
  import {useApp} from '../state/context';
  import {bots} from './bots.svelte';
  import {tightest} from '../usage';
  import {usageRows} from '../state/usage.svelte';
  import {openFromBots} from './open';
  import {active,coordinate,insights,watches,repeatedFailure} from './insights';
  import type {Bot,BotActivity,ThreadShell} from '../protocol/types';
  let {bot,rows}:{bot:Bot;rows:BotActivity[]}=$props();
  const app=useApp();
  const b=bots(app);
  const list=$derived(active([...app.shells.values()],app.minute));
  const watched=$derived(list.filter(s=>watches(s,bot.watch)));
  const signals=$derived.by(()=>{
    const findings=insights(watched,rows.filter(r=>r.botId===bot.id),app.minute);
    const thread=watched.find(s=>s.id===app.detail?.id);
    const reply=thread && app.detail?.entries.findLast(e=>e.type!=='notice');
    if(thread && reply?.type==='agent' && repeatedFailure(reply.steps))
      findings.unshift({title:'The last three attempts at the same step failed',threads:[thread]});
    return findings;
  });
  const quota=$derived(usageRows(app).visible.flatMap(u=>{
    const left=tightest(u)?.left;
    return left!==undefined && left<=100-(bot.watch.limitPct??90)?[app.agentName(u.agentId)+' · '+left+'% remaining']:[];
  }));
  const key='lumen.insights.off';
  function enabled(){try{return localStorage.getItem(key)!=='yes'}catch{return true}}
  let show=$state(enabled());
  let from=$state(''), to=$state(''), task=$state(''), sending=$state(false);
  const source=$derived(list.find(s=>s.id===from));
  const dest=$derived(list.find(s=>s.id===to));
  function label(s:ThreadShell){
    return [app.project(s.projectId)?.name,s.title||'Untitled',app.agentName(s.agentId),app.machine(s.machineId)?.name].filter(Boolean).join(' · ');
  }
  const blocked=$derived(!bot.on || b.paused || bot.run==='waiting' || bot.run==='working' || app.status!=='open' || !!app.guest);
  async function ask(text:string){
    if(blocked || sending) return;
    sending=true;
    try{if(await b.send(bot.id,text)) b.open(bot.id,'chat')}finally{sending=false}
  }
</script>
<section class="bo-panel assistant-today">
  <details open={show && (signals.length>0 || quota.length>0)}>
    <summary>{bot.name}’s briefing {show?'· '+watched.filter(s=>s.updatedAt>=app.minute-86400000).length+' updated in 24h':''}</summary>
    <label class="bo-row"><input type="checkbox" checked={show} onchange={e=>{show=e.currentTarget.checked;try{localStorage.setItem(key,show?'no':'yes')}catch{app.warn('Saved for this view only.')}}}/>Show local insights on this device</label>
    {#if show}
      {#each quota as q}<p>{q}</p>{/each}
      {#each signals.slice(0,6) as signal}
        <strong>{signal.title}</strong>
        {#each signal.threads.slice(0,4) as s}
          <button class="lk k" onclick={()=>openFromBots(app,s.id)}>{label(s)} →</button>
        {/each}
      {:else}<p>No new patterns in watched threads.</p>{/each}
      <button class="lk k" disabled={sending||blocked} onclick={()=>ask('Prepare a morning briefing across my projects using current thread state. Group failures, changes since yesterday, decisions and work that can resume. Link the sources. Do not send anything or change threads.')}>Ask for a full briefing</button>
    {/if}
  </details>
  <details>
    <summary>Coordinate two threads</summary>
    <label>Read from<select class="field" bind:value={from}><option value="">Choose a source</option>{#each list as s}<option value={s.id}>{label(s)}</option>{/each}</select></label>
    <label>Send findings to<select class="field" bind:value={to}><option value="">Choose a destination</option>{#each list as s}<option value={s.id} disabled={s.id===from}>{label(s)}</option>{/each}</select></label>
    <textarea class="field area" aria-label="Coordination instructions" rows="3" bind:value={task} placeholder="Ask Claude to review the authentication change…"></textarea>
    {#if source && dest && from!==to}
      <p>{label(source)} → {label(dest)}</p>
      <p>{source.projectId!==dest.projectId?'Shares findings across projects. ':''}Destination access · {dest.access}. {bot.name}’s permissions still apply.</p>
      <details><summary>Preview request</summary><p>{coordinate(from,to,task)}</p></details>
    {/if}
    {#if blocked}<p>Connect and wait for {bot.name} to be available.</p>{/if}
    <button class="btn pri k" disabled={sending||blocked||!source||!dest||from===to||!task.trim()} onclick={()=>ask(coordinate(from,to,task))}>Ask {bot.name} to coordinate</button>
  </details>
</section>
<style>
 section{background:linear-gradient(115deg,var(--color-acc-pale),transparent)}
 details{min-width:0;overflow-wrap:anywhere}
 select,textarea{display:block;width:100%;margin:6px 0}
 button.lk{display:block;white-space:normal;text-align:left}
 details :is(p,strong,label,button){margin-top:8px}
 p{white-space:pre-wrap}
</style>
