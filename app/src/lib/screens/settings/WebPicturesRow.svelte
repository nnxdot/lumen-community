<script lang="ts">
  // Round 15, lane visuals: Settings → Appearance → "Pictures from the web" (media/web-pictures.svelte.ts). Off by
  // default: a reply's web picture asks once per thread. A preference of this device. Drawn as General's switches.
  import { web, setAlways, WW } from '../../media/web-pictures.svelte';
</script>

<button class="fl sw k webpics" role="switch" aria-checked={web.always} onclick={() => setAlways(!web.always)}>
  <span class="bx" class:on={web.always}></span>
  <span class="swt"><b>{WW.row}</b><span>{WW.help}</span></span>
</button>
