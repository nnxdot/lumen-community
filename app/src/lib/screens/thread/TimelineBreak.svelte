<script lang="ts">
  import { useApp } from '../../state/context';
  import { dateLabel, type Marker } from './timeline';

  let { marker }: { marker: Marker } = $props();
  const app = useApp();
  const stamp = $derived(new Date(marker.at));
  const label = $derived([
    marker.session,
    marker.date ? dateLabel(marker.at, app.minute) : '',
    stamp.toLocaleTimeString(undefined, { hour:'numeric', minute:'2-digit' })
  ].filter(Boolean).join(' · '));
</script>

<div class="timeline-break" class:session={!!marker.session}>
  <time datetime={stamp.toISOString()} title={stamp.toLocaleString()}>{label}</time>
</div>

<style>
  .timeline-break { display:flex; align-items:center; justify-content:center; gap:12px; min-height:36px; padding:7px 0; color:var(--color-m2); text-align:center; font:500 12px/18px var(--font-sans); }
  .timeline-break::before, .timeline-break::after { content:''; flex:1; height:1px; background:var(--color-rule); }
  time { max-width:88%; text-wrap:balance; }
  .session time { color:var(--color-m1); }
</style>
