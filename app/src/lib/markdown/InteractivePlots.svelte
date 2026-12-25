<script lang="ts">
  import { useApp } from '../state/context';
  import { colourOf } from './visual';
  import { costFlow, fileMap, type Interactive } from './interactive';

  import { schedule as plan, percent } from './inspect';
  import type { Picks } from './selections.svelte';
  let { picks,data,unit,thread,showFile,summary=$bindable('') }:{
    picks:Picks; data:Interactive; unit:string; thread?:string; showFile:(path:string)=>Promise<void>;summary?:string
  }=$props();
  const app=useApp();
  let width=$state(0);
  const index=$derived(picks.index),serial=$derived(picks.serial),right=$derived(picks.right);
  function choose(i:number){
    picks.index=i;
    picks.cut=0;
  }
  function endpoint(i:number,to:boolean){
    if(right===to){picks.index=i;picks.other=-1;}
    else {picks.other=index;picks.index=i;picks.right=to;}
  }
  const value=(n:number)=>n.toLocaleString('en',{maximumSignificantDigits:10})+(unit?' '+unit:'');
  const lanes=$derived(data.kind==='build-lanes'?data.lanes:[]);
  const schedule=$derived(plan(lanes,serial,index,picks.cut));
  const original=$derived(Math.max(...lanes.map(l=>l.start+l.duration)));
  const canSimulate=$derived(lanes.some(l=>l.depends?.length));
  const elapsed=$derived(Math.max(...schedule.map(l=>l.end)));
  const total=$derived(schedule.reduce((t,l)=>t+l.duration,0));
  const path=$derived.by(()=>{
    const critical=new Set<number>();
    if(!canSimulate||serial)return critical;
    for(let i=schedule.length-1;i>=0;i--){
      const phase=schedule[i];
      if(phase.end===elapsed)critical.add(i);
      if(!critical.has(i))continue;
      const prior=phase.depends??[];
      const finish=Math.max(...prior.map(j=>schedule[j].end));
      for(const j of prior)if(schedule[j].end===finish)critical.add(j);
    }
    return critical;
  });
  const links=$derived(data.kind==='cost-flow'?data.links:[]);
  const flow=$derived(links.length?costFlow(links):null);
  const node=$derived((right?flow?.right:flow?.left)?.[index]);
  const branches=$derived(links.filter(l=>(right?l.to:l.from)===node?.name));
  const other=$derived((right?flow?.left:flow?.right)?.[picks.other]);
  const route=$derived.by(()=>{
    if(!other||!node)return '';
    const amount=branches.filter(l=>(right?l.from:l.to)===other.name).reduce((a,l)=>a+l.value,0);
    const [a,b]=right?[other,node]:[node,other];
    return a.name+' → '+b.name+' · '+value(amount)+' · '+percent(amount,a.value)+' of '+a.name+' · '+percent(amount,b.value)+' of '+b.name;
  });
  const tiles=$derived(data.kind==='file-map'?data.tiles:[]);
  const group=$derived(picks.files.map(i=>tiles[i]));
  const combined=$derived.by(()=>{
    if(!group.length)return '';
    const amount=group.reduce((a,t)=>a+t.value,0);
    const counts=group.every(t=>t.added!==undefined||t.removed!==undefined)?
      ' · +'+group.reduce((a,t)=>a+(t.added??0),0)+' −'+group.reduce((a,t)=>a+(t.removed??0),0):'';
    return group.length+' selected · '+value(amount)+counts+' · '+percent(amount,tiles.reduce((a,t)=>a+t.value,0))+' of total';
  });
  function toggle(i:number){
    picks.files=picks.files.includes(i)?picks.files.filter(x=>x!==i):[...picks.files,i];
  }
  const height=$derived(Math.min(460,Math.max(235,width*.54)));
  const boxes=$derived(fileMap(tiles,width,height));
  const file=$derived(tiles[index]);
  const fileName=$derived(file?.file??file?.label);
  const changes=$derived([file?.added!=null?'+'+file.added:'',file?.removed!=null?'−'+file.removed:''].filter(Boolean).join(' '));
  $effect(()=>{
    if(data.kind==='build-lanes'){
      const l=schedule[index];
      summary=`${picks.cut?'Simulation · ':''}${serial?'Serial':'Scheduled'} · ${value(elapsed)} elapsed. ${l.label} · ${value(l.start)} – ${value(l.end)} (${value(l.duration)})`;
    }else if(data.kind==='cost-flow' && node){
      summary=route||node.name+' · '+value(node.value)+' · '+branches.slice(0,20).map(l=>l.from+' → '+l.to+' '+value(l.value)).join(', ')+(branches.length>20?' …':'');
    }else if(file)summary=combined?combined+' · '+group.map(t=>t.file??t.label).join(', '):[fileName,value(file.value),changes].filter(Boolean).join(' · ');
  });
</script>

{#if data.kind==='build-lanes'}
  <div class="iv-pair iv-wrap">
    <div><strong class="iv-elapsed">{value(elapsed)}</strong> elapsed</div>
    <div class="vc-seg" role="group" aria-label="Build order">
      <button aria-pressed={!serial} onclick={()=>picks.serial=false}>Scheduled</button>
      <button aria-pressed={serial} onclick={()=>picks.serial=true}>Serial</button>
    </div>
  </div>
  <div class="iv-lanes">
    {#each schedule as lane,i (i)}
      <button class="iv-lane" onclick={()=>choose(i)} aria-pressed={index===i}>
        <span>{lane.label}</span>
        <span class="iv-rail"><i style:margin-left={lane.start/(elapsed||1)*100+'%'} style:width={lane.duration/(elapsed||1)*100+'%'} style:background={canSimulate&&!serial?(path.has(i)?'var(--color-acc)':'var(--color-line)'):colourOf(i,lanes.length)}></i></span>
        <span>{value(lane.duration)}</span>
      </button>
    {/each}
  </div>
  {@const phase=schedule[index]}
  <div class="iv-detail" aria-live="polite">
    {#if canSimulate&&!serial}<small>Critical path · {schedule.filter((_,i)=>path.has(i)).map(l=>l.label).join(' · ')}</small>{/if}
    <b>{phase.label} · {value(phase.start)} – {value(phase.end)}</b>
    {#if canSimulate}
      <label class="iv-cut">
        Shorten {phase.label} by {value(picks.cut)}
        <input type="range" aria-label="Shorten selected phase" min="0" max={lanes[index].duration} step={Number.isInteger(lanes[index].duration)?1:lanes[index].duration/100} bind:value={picks.cut}/>
      </label>
      {#if picks.cut}
        <div>Simulation · {value((serial?lanes.reduce((a,l)=>a+l.duration,0):original)-elapsed)} saved</div>
        <button class="vc-action" onclick={()=>picks.cut=0}>Original timing</button>
      {/if}
    {/if}
    {#if phase.detail}<div>{phase.detail}</div>{/if}
    <small>{value(total)} total work · {value(elapsed)} elapsed</small>
  </div>
{:else if data.kind==='cost-flow' && flow && node}
  <div class="iv-pair"><b>From</b><b>{value(links.reduce((t,l)=>t+l.value,0))} total</b><b>To</b></div>
  <div class="iv-flow">
    {#each [flow.left,flow.right] as nodes,side (side)}
      <div class="iv-nodes">
        {#each nodes as n,i (i)}
          <button aria-pressed={(right===!!side?index:picks.other)===i} onclick={()=>endpoint(i,!!side)}>
            <b>{n.name}</b><span>{value(n.value)}</span>
          </button>
        {/each}
      </div>
      {#if side===0}
        <svg viewBox={'0 0 100 '+flow.height} preserveAspectRatio="none" role="img" aria-label="Flow amounts by source and destination" style:height={flow.height+'px'}>
          {#each flow.bands as band,i (i)}
            <path d={band.d} fill={colourOf(band.i,flow.left.length)} opacity={(right?band.j:band.i)===index&&(!other||(right?band.i:band.j)===picks.other)?1:0.15}/>
          {/each}
        </svg>
      {/if}
    {/each}
  </div>
  <div class="iv-detail" aria-live="polite">
    {#if route}
      <div class="iv-route">{route}</div><button class="vc-action" onclick={()=>picks.other=-1}>Show all routes</button>
    {/if}
    <div><b>{node.name} · {value(node.value)}</b></div>
    {#each branches as link,i (i)}
      <div class="iv-pair"><span>{link.from} → {link.to}</span><span>{value(link.value)}</span></div>
    {/each}
  </div>
{:else if data.kind==='file-map' && file}
  <div class="iv-pair"><b>{tiles.length} {tiles.length===1?'file':'files'}</b><b>{value(tiles.reduce((n,f)=>n+f.value,0))} total</b></div>
  <div class="iv-map" bind:clientWidth={width} style:height={height+'px'}>
    {#each boxes as box (box.id)}
      {@const f=tiles[box.id]}
      {#if box.w>=24 && box.h>=24}
        <button style:left={box.x+'px'} style:top={box.y+'px'} style:width={box.w+'px'} style:height={box.h+'px'}
          style:--tone={colourOf(box.id%8,tiles.length)} aria-pressed={picks.files.length?picks.files.includes(box.id):index===box.id} aria-label={f.label+' · '+value(f.value)} onclick={()=>{choose(box.id);toggle(box.id);}}>
          {#if box.w>45 && box.h>36}<b>{f.label.split('/').at(-1)}</b>{#if box.h>52}<span>{value(f.value)}</span>{/if}{/if}
        </button>
      {:else}
        <i style:left={box.x+'px'} style:top={box.y+'px'} style:width={box.w+'px'} style:height={box.h+'px'} style:background={colourOf(box.id%8,tiles.length)}></i>
      {/if}
    {/each}
  </div>
  <select aria-label="Inspect file" value={index} onchange={e=>choose(e.currentTarget.selectedIndex)}>
    {#each tiles as t,i (i)}<option value={i}>{t.file??t.label} · {value(t.value)}</option>{/each}
  </select>
  <div class="iv-detail" aria-live="polite">
    <b>{fileName}</b>
    <button class="vc-action" onclick={()=>toggle(index)}>{picks.files.includes(index)?'Remove from selection':'Add to selection'}</button>
    {#if combined}<div>{combined}</div><button class="vc-action" onclick={()=>picks.files=[]}>Clear selection</button>{/if}
    <div>{value(file.value)} {changes}</div>
    {#if file.detail}<div>{file.detail}</div>{/if}
    {#if file.file && thread && !app.guest && app.shells.get(thread)?.projectId && app.has('files-panel')}
      <button class="vc-lk" onclick={()=>file.file && showFile(file.file)}>Open file</button>
    {/if}
  </div>
{/if}
