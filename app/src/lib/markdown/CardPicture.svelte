<script lang="ts">
  import { useApp } from '../state/context';
  import { show } from '../media/files';
  import { scrollerOf } from '../media/near';
  let { path, thread, alt }: { path:string; thread?:string; alt:string } = $props();
  const app = useApp();
  let near = $state(false), url = $state(''), failed = $state(false), retry = $state(0);
  function observe(el:HTMLElement) {
    const observer = new IntersectionObserver(entries=>{
      if(entries.some(e=>e.isIntersecting)){near=true;observer.disconnect();}
    },{root:scrollerOf(el),rootMargin:'400px'});
    observer.observe(el);
    return { destroy:()=>observer.disconnect() };
  }
  $effect(()=>{
    if (!near) return;
    void retry;
    let valid=true;
    failed=false; url='';
    show(app,thread,path).then(pic=>{
      if(valid){url=pic.url;failed=!pic.url;}
    },()=>{if(valid)failed=true;});
    return ()=>{valid=false;};
  });
</script>

<div use:observe>
  {#if failed}
    <button onclick={()=>retry++} aria-label={'Retry '+alt}>Retry image</button>
  {:else if url}
    <img src={url} {alt} onerror={()=>failed=true}/>
  {:else}
    <span>Loading…</span>
  {/if}
</div>

<style>
  div{width:100%;height:100%;display:grid;place-items:center;overflow:hidden;background:var(--s1);font-size:12px;color:var(--color-m1)}
  div img{width:100%;height:100%;min-height:0;object-fit:contain;display:block;border-radius:0;margin:0}
  button{cursor:pointer;color:var(--color-acc-tx);font:inherit;text-decoration:underline}
</style>
