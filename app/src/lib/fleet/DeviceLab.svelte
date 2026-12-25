<script lang="ts">
  import { useApp } from '../state/context';
  import { attach, b64 } from '../state/work.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  const app=useApp();
  type Device={target:string;name:string;control:boolean};
  let open=$state(false),busy=$state(false),error=$state(''),message=$state('');
  let devices=$state<Device[]>([]), device=$state<Device>(), frame=$state(''),paused=$state(false);
  let width=0,height=0, epoch=0, rotation=0;
  let apk=$state<File>();
  const android=$derived(device?.target.startsWith('android:'));
  const call=(action:string,target?:string,points?:number[],apk?:string)=>app.engine.call('device.lab',{action,target,points,apk});
  function close() {epoch++;open=false;device=undefined;frame='';apk=undefined;busy=false;paused=false;error=message='';devices=[]}
  async function discover(){
    close(); open=true;busy=true;
    const tag=epoch;
    try {
      const r=await call('list');
      if(tag!==epoch)return;
      devices=r.devices??[];
      message=devices.length?'Choose a device to show its screen here.': 'Start an Android emulator, authorize a USB device or boot an iOS simulator. Device tools must be installed on '+(app.machineName?.trim() || 'the connected computer')+'.';
    } catch{if(tag===epoch)error='Could not check devices.'}
    finally{if(tag===epoch)busy=false}
  }
  $effect(()=>{
    const selected=device;
    if(!selected||paused||!open)return;
    let stop=false,timer:ReturnType<typeof setTimeout>;
    async function pull(target:string){
      if(stop)return;
      if (!document.hidden && app.status==='open') {
        try {
          const r=await call('frame',target);
          if(stop)return;
          if(!r.jpeg||!r.width||!r.height)throw Error();
          frame='data:image/jpeg;base64,'+r.jpeg;width=r.width;height=r.height;
        }catch{
          if(!stop){error='Screen unavailable. Check the device and resume.';paused=true}
          return;
        }
      }
      if(!stop)timer=setTimeout(()=>pull(target),document.hidden?800:125);
    }
    void pull(selected.target);
    return ()=>{stop=true;clearTimeout(timer)};
  });
  async function action(op:string,points?:number[],file?:File){
    if(busy||!device)return;
    const target=device.target, tag=epoch;
    busy=true;error=message='';
    try {
      let id:string|undefined;
      if(file){
        if(file.size>20*1024*1024||!file.name.toLowerCase().endsWith('.apk')){error='Choose an APK up to 20 MB.';return}
        const start=await app.engine.call('attachment.begin',{name:file.name,mime:'application/vnd.android.package-archive',size:file.size});
        const size=192*1024;
        for(let at=0;at<file.size;at+=size){
          if(epoch!==tag)return;
          await app.engine.call('attachment.chunk',{id:start.id,seq:at/size,data:b64(new Uint8Array(await file.slice(at,at+size).arrayBuffer()))});
        }
        if(epoch!==tag)return;
        id=(await app.engine.call('attachment.end',{id:start.id})).attachment.id;
      }
      if(epoch!==tag)return;
      await call(op,target,points,id);
      if(file&&tag===epoch){message='APK installed';apk=undefined}
    }catch{if(tag===epoch)error=file?'Installation failed. Check your APK and the device.':'Device did not accept that action.'}
    finally{if(tag===epoch)busy=false}
  }
  let start:number[]|undefined;
  function point(e:PointerEvent){
    const r=(e.currentTarget as HTMLElement).getBoundingClientRect();
    return [Math.max(0,Math.min(width-1,Math.floor((e.clientX-r.left)/r.width*width))),Math.max(0,Math.min(height-1,Math.floor((e.clientY-r.top)/r.height*height)))];
  }
  function review(){
    const bytes=Uint8Array.from(atob(frame.split(',')[1]),x=>x.charCodeAt(0));
    close();app.closeSheet();
    if(app.phone)app.pstack=[];
    app.startNew();
    if(!app.newThread)return;
    attach(app,app.newKey?'new:'+app.newKey:'new',[new File([bytes],'device.jpg',{type:'image/jpeg'})]);
    if(!app.newThread.text)app.newThread.text='Review this screen and suggest the next steps to test it.';
  }
</script>
<button class="btn out k lab-open" onclick={discover}>Simulators and emulators</button>
{#if open}
  <R9Sheet title={device?.name??'Simulators and emulators'} onClose={close} wide>
    <div class="lab">
      {#if device}
        {#if frame}
          <button class="surface" disabled={!device.control||paused||busy} aria-label="Touch the device screen"
            onpointerdown={e=>{e.currentTarget.setPointerCapture(e.pointerId);start=point(e)}}
            onpointercancel={()=>start=undefined}
            onpointerup={e=>{if(!start)return; const end=point(e);void (Math.hypot(start[0]-end[0],start[1]-end[1])<10?action('tap',end):action('swipe',[...start,...end]));start=undefined}}>
            <img src={frame} draggable="false" alt={device.name} />
          </button>
        {:else if !error}<span>Connecting…</span>{/if}
        {#if !device.control}<span>View only · Install idb on your Mac to tap and swipe.</span>{/if}
        <div class="controls">
          <button onclick={()=>{paused=!paused;error=''}}>{paused?'Resume':'Pause'}</button>
          <button disabled={!frame} onclick={review}>Ask agent about screenshot</button>
          {#if android}
            <button disabled={busy} onclick={()=>action('back')}>Back</button>
            <button disabled={busy} onclick={()=>action('rotate',[rotation=(rotation+1)%4])}>Rotate</button>
            <button disabled={busy} onclick={()=>action('auto')}>Auto rotate</button>
          {/if}
          <button disabled={busy} onclick={discover}>Switch device</button>
        </div>
        {#if android}
          <label>APK up to 20 MB <input type="file" accept=".apk" disabled={busy} onchange={e=>apk=e.currentTarget.files?.[0]}/></label>
          {#if apk}<button disabled={busy} onclick={()=>action('install',undefined,apk)}>Install {apk.name} on {device.name}</button>{/if}
        {/if}
      {:else}
        <div class="lab-header">
          <strong>{app.machineName || app.machines.find(m => m.self)?.name || 'This computer'}</strong>
          <button class="k" disabled={busy} onclick={discover}>Refresh</button>
        </div>
        {#each devices as d (d.target)}
          <button class="target k" onclick={()=>{epoch++;device=d;error=message='';rotation=0}}>
            <span><strong>{d.name}</strong><small>{d.target.startsWith('android:') ? 'Android' : 'iOS'} · {d.control ? 'Ready' : 'View only'}</small></span>
            <b>Start stream</b>
          </button>
        {/each}

      {/if}
      <span role="status">{busy?'Working…':error||message}</span>
    </div>
  </R9Sheet>
{/if}
<style>
  .lab-open { min-height: 44px; color: var(--color-acc-tx); overflow-wrap: anywhere; text-align: start; }
  .lab,.controls {display:flex;gap:10px;min-width:0;flex-wrap:wrap;align-items:center;justify-content:center}
  .lab {padding:12px;flex-direction:column;overflow-wrap:anywhere;font-size:13px;text-align:center}
  .lab button,.lab label {max-width:100%; border-radius:var(--radius-8);background:var(--color-hov);padding:10px;min-height:40px}
  .lab-header { align-self:stretch; display:flex; justify-content:space-between; align-items:center; gap:10px; text-align:start; }
  .lab .target { width:100%; display:flex; gap:12px; align-items:center; text-align:start; padding:14px; }
  .target small { display:block; color:var(--color-m1); margin-top:4px; font-size:12px; }
  .target b { color:var(--color-acc-tx); margin-inline-start:auto; flex:none; }
  .lab input {max-width:100%}
  .lab .surface {padding:0;touch-action:none;line-height:0;overflow:hidden;opacity:1}
  .surface img {max-height:48dvh;max-width:100%;display:block;pointer-events:none}
</style>
