<script lang="ts">
  import type {Bot} from '../protocol/types';
  import { FACE_COLOURS } from './palette';
  import BotFace from './BotFace.svelte';
  let { list }: {list: Bot[]} = $props();
  const trio = $derived([list[1],list[0],list[2]]);
</script>
<svg viewBox="0 0 340 162" fill="none" stroke="var(--color-tx)" stroke-width="2.5" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">
 <g stroke="none" fill="var(--color-bot)"><path d="M44 26q1 13 11 14-10 1-11 14-1-13-11-14 10-1 11-14M287 24q1 9 8 10-7 1-8 10-1-9-8-10 7-1 8-10"/><circle cx="225" cy="17" r="3"/><circle cx="23" cy="80" r="2.5"/></g>
 <path d="M98 17q1 10 9 11-8 1-9 11-1-10-9-11 8-1 9-11M310 70q1 9 8 10-7 1-8 10-1-9-8-10 7-1 8-10" fill="var(--color-amber)" stroke="none"/>
 {#each trio as bot,i}
   {@const size = i===1 ? 90 : 72}
   {@const shown = bot ?? {id:'sample'+i, face:{color:FACE_COLOURS[[4,0,5][i]],initials:['S','L','P'][i]}}}
   <foreignObject stroke="none" x={[52,125,215][i]} y={i===1?1:43} width={size} height={size}>
     <div style:line-height="0"><BotFace bot={shown} size="big" px={size}/></div>
   </foreignObject>
 {/each}
 <path d="M14 134H328M43 142H82M254 142H288" stroke="var(--color-bot)"/>
 <rect x="62" y="120" width="46" height="13" rx="6" fill="var(--color-greenbg)"/><path fill="var(--color-amberbg)" d="M72 107h29q9 7 0 13H72q-8-8 0-13Z"/><path d="M77 114h19m-10 13h11"/>
 <path d="M245 106h25v27h-25z" fill="var(--color-amberbg)"/><path d="M270 111q18 2 0 15M251 116v2m11-2v2"/>
 <path d="M30 113Q7 97 8 116q12 14 22 0Q22 85 44 88q7 13-14 25" fill="var(--color-green)"/><path d="M19 113h25l-4 21H23Z" fill="var(--color-amber)"/>
 <path d="M103 85Q102 79 110 79H228Q235 79 234 86L226 130H111Z" fill="var(--color-s1)"/><path d="M104 128H234Q235 134 228 134H111Q103 134 104 128Z" fill="var(--color-m2)"/>
 <path d="M158 92v13q0 12 12 12h12m-16-25v11q0 6 6 6h10" stroke-width="4" stroke="var(--color-tx)"/><circle cx="178" cy="97" r="3.6" stroke="none" fill="var(--color-acc)"/></svg>
