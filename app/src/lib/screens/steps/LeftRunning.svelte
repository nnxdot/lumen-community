<script lang="ts">
  // Above a computer's message box (THREAD-19, HELPERS.md): a quiet row for each thing the agent left running in
  // the background while its turn is open (a dev server, a watch on CI), with its state and how long it has run.
  // Nothing when there is none. A phone and the Fold list them at the end of the reply instead (WaitLine).
  import { useApp } from '../../state/context';
  import { stepsCss, useStepsCss } from './css.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { duration } from '../../time';
  import { WS } from '../../words-steps';
  import { leftRunning } from './subagents';

  let { id }: { id: string } = $props();
  const app = useApp();
  useStepsCss();
  const entry = $derived.by(() => {
    const d = app.detail?.id === id ? app.detail : null;
    const last = d?.entries.findLast((x) => x.type === 'agent');
    return last?.type === 'agent' && last.state === 'working' ? last : undefined;
  });
  const left = $derived(entry ? leftRunning(entry.steps) : []);
  const time = (ms: number) => duration(ms).replace(/\.\ds$/, 's');
</script>

{#if left.length && stepsCss.ready}
  <ul class="lr" aria-label={WS.leftList}>
    {#each left as l (l.id)}
      <li>
        <Icon name={l.watch ? 'eye' : 'terminal'} size={14} />
        <span class="lrc ell">{l.watch ? (l.detail ?? l.command) : (l.command ?? l.detail)}</span>
        <span class="lrs">{l.watch ? WS.leftWatching : WS.leftRunning}</span>
        <span class="tm">{time(app.now - l.startedAt)}</span>
      </li>
    {/each}
  </ul>
{/if}
