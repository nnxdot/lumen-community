<script lang="ts">
  import { onDestroy } from 'svelte';
  import { Dialog } from 'bits-ui';
  import { useApp } from '../state/context';
  import DialogHead from '../ui/DialogHead.svelte';
  import { attach } from '../state/work.svelte';
  import type { PreviewCtl } from './preview.svelte';
  import { difference,feedback,type Mark } from './compare';
  let {ctl,open=$bindable(false)}:{ctl:PreviewCtl;open:boolean}=$props();
  const app=useApp();
  type Shot={url:string;blob:Blob;page:string;w:number;h:number};
  let first=$state.raw<Shot>(),last=$state.raw<Shot>();
  let busy=$state(false),error=$state(''),slider=$state(50),pct=$state<number>();
  let watch=$state(false),marks=$state<Mark[]>([]);
  let generation=0;
  function reset(){
    generation++;
    for (const shot of [first,last]) if(shot) URL.revokeObjectURL(shot.url);
    first=last=undefined;
    pct=undefined;
    marks=[]; watch=busy=false; error='';
  }
  onDestroy(reset);
  async function capture(auto=false) {
    if(busy || ctl.toolsWhy || !ctl.frame || app.guest) return;
    const frame=ctl.frame, page=ctl.shown, w=frame.clientWidth,h=frame.clientHeight;
    const token=++generation;
    busy=true;error='';
    try{
      if(first && (page!==first.page || w!==first.w || h!==first.h)) throw new Error('Return to the same page and size or clear this review.');
      const shot=await ctl.picture();
      if(generation!==token) return;
      const blob=shot.blob;
      if(!blob || blob.size>16*1024*1024 || !['image/png','image/jpeg'].includes(blob.type)) throw new Error(shot.why || 'No usable image from Preview.');
      const result=first?await difference(first.blob,blob):undefined;
      if(generation!==token)return;
      if(ctl.shown!==page || frame!==ctl.frame || frame.clientWidth!==w || frame.clientHeight!==h) throw new Error('The preview changed during capture.');
      const data={blob,url:URL.createObjectURL(blob),page,w,h};
      if(!first){first=data;watch=true}
      else {
        if(last)URL.revokeObjectURL(last.url);
        last=data;pct=result;slider=50;marks=[];watch=false;
        if(auto)app.say('Visual review ready · '+result!.toFixed(1)+'% changed');
      }
    }catch(e){if(token===generation){watch=false;error=(e as Error).message;if(auto)app.warn(error)}}
    finally{if(token===generation)busy=false}
  }
  $effect(()=>{
    if(!watch || !first || busy || !ctl.loaded || ctl.toolsWhy || ctl.picking || ctl.shooting) return;
    const s=app.shells.get(ctl.id);
    if(s?.run==='working')return;
    // Capture only on the next load or a completed run, never while idle on a timer.
    if(ctl.revision===baselineLoad && !ran)return;
    const timer=setTimeout(()=>void capture(true),800);
    return ()=>clearTimeout(timer);
  });
  let baselineLoad=$state(0),ran=$state(false);
  $effect(()=>{if(watch && app.shells.get(ctl.id)?.run==='working')ran=true});
  function mark(e:MouseEvent){
    const box=(e.currentTarget as HTMLElement).getBoundingClientRect();
    const position=(v:number)=>Math.max(0,Math.min(100,Math.round(v*100)));
    marks.push({x:e.detail?position((e.clientX-box.left)/box.width):50,y:e.detail?position((e.clientY-box.top)/box.height):50,note:'',approved:false});
    slider=0;
  }
  function send(){
    if(!first || !last || app.guest)return;
    const files=[first,last].map((s,i)=>new File([s.blob],(i?'After':'Before')+(s.blob.type==='image/png'?'.png':'.jpg'),{type:s.blob.type}));
    files.push(new File(['Visual review · '+first.w+' × '+first.h+'\n'+feedback(marks)],'Review.txt',{type:'text/plain'}));
    attach(app,ctl.id,files);
    open=false;
  }
</script>
<Dialog.Root bind:open>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim"/>
    <Dialog.Content class="dialog compare-dialog" aria-describedby={undefined}>
      <DialogHead title="Visual review"/>
      <div class="compare">
        {#if !first}
          <p>Capture this preview before editing. The next page reload or finished run captures the same view again. Images stay here until you attach them or close Preview.</p>
        {:else}
          <b>{first.w} × {first.h} · {pct===undefined?'Baseline captured':pct.toFixed(2)+'% of sampled pixels changed'}</b>
          <button class="picture k" disabled={!last || marks.length>=12} aria-label="Mark a location on the updated preview" onclick={mark}>
            <img alt="Before" src={first.url}/>
            {#if last}
              <img class="after-image" alt="After" src={last.url} style:clip-path={'inset(0 0 0 '+slider+'%)'}/>
              <i style:left={slider+'%'}></i>
              {#each marks as m,i}<span style:left={m.x+'%'} style:top={m.y+'%'}>{i+1}</span>{/each}
            {/if}
          </button>
          {#if last}
            <label>Before <input type="range" min="0" max="100" aria-label="Compare before and after" bind:value={slider}/> After</label>
            <p>Tap the image to mark a change. Approvals are feedback for the agent.</p>
            {#each marks as m,i}
              <label>{i+1}<input type="checkbox" bind:checked={m.approved}/> Approved
                <input class="field" aria-label={'Feedback '+(i+1)} placeholder="What should change?" bind:value={m.note} maxlength="600"/>
                <button class="lk k" onclick={()=>marks.splice(i,1)}>Remove</button>
              </label>
            {/each}
          {:else}
            <label><input type="checkbox" bind:checked={watch}/> Capture after reload or a run</label>
          {/if}
        {/if}
        {#if error || ctl.toolsWhy}<p role="alert">{error || ctl.toolsWhy}</p>{/if}
        <div class="buttons">
          {#if !last}
            <button class="btn pri k" disabled={busy || !!ctl.toolsWhy} onclick={()=>{baselineLoad=ctl.revision;ran=false;void capture()}}>{busy?'Capturing…':first?'Capture after':'Capture before'}</button>
          {:else}
            <button class="btn pri k" disabled={marks.some(m=>!m.approved && !m.note.trim())} onclick={send}>Attach to draft</button>
          {/if}
          {#if first}<button class="btn out k" onclick={reset}>Clear</button>{/if}
          <button class="lk k" onclick={()=>open=false}>Back to preview</button>
        </div>
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
<style>
 :global(.dialog.compare-dialog){width:min(92vw,760px);max-width:92vw}
 .compare{overflow:auto;max-height:72dvh;display:grid;gap:12px;line-height:1.5;font-size:14px}
 .compare>*{min-width:0}
 .picture{display:block;position:relative;max-width:100%;margin:auto;cursor:crosshair;overflow:hidden;border-radius:var(--radius-14)}
 img{display:block;max-height:43dvh;max-width:100%}
 .after-image,i,span{position:absolute;top:0;left:0}
 i{height:100%;border-left:2px solid var(--color-acc)}
 span{transform:translate(-50%,-50%);background:var(--color-raise);border:2px solid var(--color-acc);width:24px;height:24px;border-radius:50%;font-weight:700;line-height:20px}
 label,.buttons{display:flex;align-items:center;gap:8px;flex-wrap:wrap}
 input:not([type=checkbox]){flex:1;min-width:90px}
</style>
