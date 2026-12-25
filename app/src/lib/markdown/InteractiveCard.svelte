<script lang="ts">
  import { untrack } from 'svelte';
  import VisualCard from './VisualCard.svelte';
  import CardPicture from './CardPicture.svelte';
  import InteractivePlots from './InteractivePlots.svelte';
  import { calculate, type Interactive } from './interactive';
  import { useApp } from '../state/context';
  import type { Picks } from './selections.svelte';
  import { affordable, schedule } from './inspect';
  import { WM } from '../media/words-media';
  import Icon from '../ui/Icon.svelte';
  import './interactive.css';

  let { picks,data,title,thread,caption,unit='',showFile,full=$bindable(false) }:{
    picks:Picks; data:Interactive; title:string; thread?:string; caption?:string; unit?:string;
    showFile:(path:string)=>Promise<void>;full?:boolean
  }=$props();
  const app=useApp();
  const fields=$derived('fields' in data?data.fields:[]);
  const defaults=()=>fields.map(f=>f.value);
  untrack(()=>{if(!picks.values.length)picks.values=defaults();});
  let saved=$state(false),plot=$state('');
  const values=$derived(saved&&picks.version?picks.version.values:picks.values);
  const image=$derived(saved&&picks.version?picks.version.image:picks.image);
  const split=$derived(picks.split);
  const icons={'before-after':'columns-2','file-map':'folder-open','build-lanes':'git-merge','cost-flow':'git-fork',controls:'sliders-horizontal',calculator:'zap'};
  const grid=$derived.by(()=>{
    if(data.kind==='cost-flow')return {head:['From','To',unit||'Value'],rows:data.links.map(x=>[x.from,x.to,String(x.value)])};
    if(data.kind==='file-map')return {head:['File',unit||'Value','Added','Removed'],rows:data.tiles.map(x=>[x.file??x.label,String(x.value),String(x.added??''),String(x.removed??'')])};
    if(data.kind==='build-lanes'){
      const rows=schedule(data.lanes,picks.serial,picks.index,picks.cut);
      return {head:['Phase','Start','Duration','Unit','Schedule'],rows:rows.map(l=>[l.label,String(l.start),String(l.duration),unit,(picks.serial?'Serial':'Scheduled')+(picks.cut?' simulation':'')])};
    }
    if(data.kind==='calculator')return {head:['Field','Value','Unit'],rows:[...fields.map((f,i)=>[f.label,String(values[i]),f.unit]),['Result',String(result??'Undefined'),unit]]};
  });
  function fit(i:number){
    const next=affordable(data,values,i);
    if(next===undefined){app.warn('No value fits the budget with the other inputs fixed.');return;}
    values[i]=next;
  }
  const entries=$derived(new Map(fields.map((f,i)=>[f.id,values[i]])));
  const result=$derived(data.kind==='calculator'?calculate(data.formula,new Map(fields.map((f,i)=>[f.id,Number(values[i])]))):null);
  const display=(n:number)=>n.toLocaleString('en',{maximumFractionDigits:data.kind==='calculator'?data.precision:4})+(unit?' '+unit:'');
  const px=(name:string,base:number,min:number,max:number)=>{
    const n=entries.get(name);
    return typeof n==='number'?Math.max(min,Math.min(max,n)):base;
  };
  const color=$derived(fields.findIndex(f=>f.type==='color'));
  const preview=$derived.by(()=>{
    if(data.kind!=='controls')return '';
    const text=data.template || fields.map(f=>f.label+' {' +f.id+'}'+f.unit).join(' · ');
    return text.replace(/\{(\w+)\}/g,(match,id)=>{
      const v=entries.get(id);
      return typeof v==='boolean'?(v?'On':'Off'):String(v??match);
    });
  });
  const summary=$derived.by(()=>{
    if(data.kind==='before-after')return picks.paired?data.left+' and '+data.right+' · paired '+(picks.zoom?'2×':'1×'):`${data.left} ${split}% · ${data.right} ${100-split}%`;
    if(!('fields' in data))return plot;
    const rows=fields.map((f,i)=>`${f.label} = ${values[i]}${f.unit}`);
    if(data.kind==='calculator')rows.push(result===null?'Undefined result':'Result = '+display(result));
    if(data.images.length)rows.push('Image = '+data.images[image]);
    return rows.join(', ');
  });
  const message=$derived(title+' — '+summary);
  function drag(event:PointerEvent & {currentTarget:HTMLElement}){
    const el=event.currentTarget;
    if(event.type==='pointerdown'){
      if(event.button!==0 || !event.isPrimary || (event.target as Element).closest('button'))return;
      el.setPointerCapture(event.pointerId);
    }
    if(!el.hasPointerCapture(event.pointerId))return;
    const rect=el.getBoundingClientRect();
    picks.split=Math.round(100*Math.min(1,Math.max(0,(event.clientX-rect.left)/rect.width)));
  }
  async function copy(){
    try {await navigator.clipboard.writeText(message);app.say(WM.copiedData);}
    catch {app.say(WM.notCopiedData);}
  }
</script>

<VisualCard {grid} vector={['cost-flow','file-map','build-lanes'].includes(data.kind)} selection={summary} {thread} icon={icons[data.kind]} kind={data.kind} {title} bind:full>
  {#snippet keys()}
    {#if fields.length || data.kind==='before-after'}
      <button class="vc-k" aria-label="Reset controls" data-tip="Reset controls" onclick={()=>{saved=false;picks.values=defaults();picks.split=50;picks.image=0;picks.zoom=picks.paired=false;}}><Icon name="vz-reset" size={16}/></button>
    {/if}
  {/snippet}
  {#snippet more()}
    <button class="vc-k" aria-label="Copy selection" data-tip="Copy selection" onclick={copy}><Icon name="vz-copy" size={16}/></button>
  {/snippet}
  {#snippet children()}
    <div class="iv">
      {#if data.kind==='before-after'}
        <div class="iv-pair iv-wrap">
          <div class="vc-seg"><button aria-pressed={!picks.paired} onclick={()=>picks.paired=false}>Divider</button><button aria-pressed={picks.paired} onclick={()=>picks.paired=true}>Paired</button></div>
          {#if picks.paired}<button class="vc-action" aria-pressed={picks.zoom} onclick={()=>picks.zoom=!picks.zoom}>{picks.zoom?'Fit':'Zoom both'}</button>{/if}
        </div>
        {#if picks.paired}
          <div class="iv-twin" class:zoom={picks.zoom}>
            <CardPicture path={data.before} {thread} alt={data.left}/>
            <CardPicture path={data.after} {thread} alt={data.right}/>
          </div>
        {:else}
        <div class="iv-compare"  role="group" aria-label="Image comparison" style:--cut={split+'%'} onpointerdown={drag} onpointermove={drag}>
          <div><CardPicture path={data.before} {thread} alt={data.left}/></div>
          <div class="iv-after"><CardPicture path={data.after} {thread} alt={data.right}/></div>
          <div class="iv-line"><span>‹ ›</span></div>
        </div>
        {/if}
        <div class="iv-pair"><span>{data.left}</span><span>{data.right}</span></div>
        {#if !picks.paired}<input type="range" min="0" max="100" aria-label="Before and after" aria-valuetext={summary} bind:value={picks.split}/>{/if}
      {:else if data.kind==='controls' || data.kind==='calculator'}
        {#if data.kind==='calculator'}
          <div class="iv-result" aria-live="polite">
            <small>{data.formula}</small>
            <strong>{result===null?'Undefined':display(result)}</strong>
            {#if result===null}
              <small>Adjust the inputs to get a finite result.</small>
            {:else if data.budget!==undefined}
              {@const rest=Math.abs(data.budget-result)<=Number.EPSILON*data.budget*4?0:data.budget-result}
              <small class:iv-over={rest<0}>{display(Math.abs(rest))} {rest<0?'over budget':'remaining'} · {display(data.budget)} budget</small>
              {#if data.budget>0}<div class="iv-track"><i style:width={Math.max(0,Math.min(100,result/data.budget*100))+'%'}></i></div>{/if}
            {/if}
          </div>
        {:else}
          <div class="iv-pair iv-wrap">
            {#if picks.version}
              <div class="vc-seg"><button aria-pressed={!saved} onclick={()=>saved=false}>Editing</button><button aria-pressed={saved} onclick={()=>saved=true}>Saved</button></div>
            {/if}
            {#if !saved}<button class="vc-action" onclick={()=>{picks.version={values:[...values],image};saved=true;}}>{picks.version?'Replace saved version':'Save version'}</button>{/if}
          </div>
          <div class="iv-board">
            <div class="iv-preview" style:border-radius={px('radius',18,0,72)+'px'} style:--tone={color<0?'var(--color-acc)':String(values[color])}>
              {#if data.images.length}
                <div class="iv-picture" style:opacity={px('opacity',100,0,100)/100}>
                  <CardPicture path={data.images[image]} {thread} alt={title}/>
                </div>
              {/if}
              <div class="iv-sample" style:font-size={px('fontSize',20,10,64)+'px'} style:padding={px('padding',16,0,48)+'px'}>
                {preview}
              </div>
            </div>
          </div>
          {#if !saved&&data.images.length>1}
            <div class="iv-images">
              {#each data.images as path,i (i)}
                <button aria-label={'Image '+(i+1)} aria-pressed={i===image} onclick={()=>picks.image=i}><CardPicture {path} {thread} alt=""/></button>
              {/each}
            </div>
          {/if}
        {/if}
        {#if !saved}<div class="iv-controls">
          {#each fields as field,i (field.id)}
            <div class="iv-field"><label>
              <span class="iv-pair">{field.label}
                {field.unit}{#if field.type==='color'}<output>{values[i]}{field.unit}</output>{/if}
              </span>
              {#if field.type==='range'}
                <input type="number" min={field.min} max={field.max} step={field.step} value={Number(values[i])} aria-label={'Exact '+field.label}
                  oninput={e=>{const n=e.currentTarget;if(n.value&&n.validity.valid)values[i]=n.valueAsNumber;}}
                  onblur={e=>e.currentTarget.value=String(values[i])}/>
                <input type="range" min={field.min} max={field.max} step={field.step} aria-label={field.label} bind:value={values[i]}/>
              {:else if field.type==='select'}
                <select bind:value={values[i]}>{#each field.options as option}<option>{option}</option>{/each}</select>
              {:else if field.type==='toggle'}
                <input type="checkbox" checked={values[i]===true} onchange={e=>values[i]=e.currentTarget.checked}/>
              {:else if field.type==='color'}
                <input aria-label={field.label} type="color" bind:value={values[i]}/>
              {:else}
                <input type="text" maxlength="300" bind:value={values[i]}/>
              {/if}
            </label>
            {#if data.kind==='calculator'&&data.budget!==undefined&&(field.max-field.min)/field.step<=10000}
              <button class="vc-action" onclick={()=>fit(i)}>Max {field.label} within budget</button>
            {/if}
            </div>
          {/each}
        </div>{/if}
      {:else}
        <InteractivePlots {picks} {data} {unit} {thread} {showFile} bind:summary={plot}/>
      {/if}
    </div>
  {/snippet}
  {#snippet foot()}{#if caption}<span class="vc-cap">{caption}</span>{/if}{/snippet}
</VisualCard>
