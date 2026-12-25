<script lang="ts">
  import Blot from '../ui/Blot.svelte';
  import { FACE_COLOURS } from '../bots/palette';
  let {id, present=false}:{id:string;present?:boolean}=$props();
  const index=$derived(Array.from(id).reduce((n,c)=>(n*33+c.charCodeAt(0))>>>0,0));
</script>

<span class="tm-avatar" class:present aria-hidden="true">
  <Blot mark={id} color={FACE_COLOURS[index%FACE_COLOURS.length]}/>
</span>
