<script lang="ts">
  import {blots,expression} from './palette';
  import Blot from '../ui/Blot.svelte';
  import type {BotFace} from '../protocol/types';
  let {face, choose}: { face: BotFace; choose: (key:string)=>void }=$props();
</script>
<details class="expressions">
  <summary>Expression · {face.picture ? 'Custom picture' : expression(face.blot, face.initials)}</summary>
  <div class="emotes">
    {#each blots as key}
      <button class="k" title={key} aria-label={key} aria-pressed={!face.picture && expression(face.blot,face.initials)===key} onclick={()=>choose(key)}>
        <Blot color={face.color} blot={key} />
      </button>
    {/each}
  </div>
</details>
<style>
  .expressions { margin:8px 0 12px; font-size:13px; min-width:0; }
  summary { cursor:pointer; color:var(--color-acc-tx); padding:8px 0; }
  .emotes { display:grid; grid-template-columns:repeat(auto-fit,minmax(42px,1fr)); gap:4px; padding:3px; max-width:480px; }
  button { display:grid; place-items:center; border-radius:var(--radius-10); height:44px; padding:5px; }
  button :global(svg) {width:34px; height:34px;}
  button[aria-pressed=true] {outline:2px solid var(--color-acc);}
  button:hover {background:var(--color-hov)}
</style>
