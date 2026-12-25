<script lang="ts">
  // AGENTS-B.md: what a reply used, as its agent reported it (feature `spent`), under the reply once it has ended.
  // Its words are here, not in words-agents.ts, so the first script does not take Settings' words with them.
  import type { AgentEntry } from '../protocol/types';
  import { useApp } from '../state/context';
  import { dot, n0 } from '../words';
  import { WSL } from './words-spent';
  import './access-note.css';
  import { spentPref } from './spent-pref.svelte';

  let { e }: { e: AgentEntry } = $props();
  const app = useApp();
  const TIP = WSL.tip;
  const say = (s: NonNullable<AgentEntry['spent']>) =>
    dot(
      s.input !== undefined ? `${n0(s.input)} in` : '',
      s.output !== undefined ? `${n0(s.output)} out` : '',
      s.cacheRead ? `${n0(s.cacheRead)} from cache` : '',
      s.costUsd !== undefined ? `$${s.costUsd < 0.01 ? s.costUsd.toFixed(3) : s.costUsd.toFixed(2)}` : '',
    );
  // Round 17: none where this device has "Show what each reply used" off (Settings → General).
  const words = $derived(app.has('spent') && spentPref.on && e.spent && e.state !== 'working' ? say(e.spent) : '');
</script>

{#if words}<p class="spent" data-spent data-tip={TIP} aria-label="{TIP}: {words}">{words}</p>{/if}
