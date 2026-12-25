<script lang="ts">
  // THREAD-08: a failure that says what is wrong, in the current Lumen's kinds (Messages.kt ErrorBanner): the agent
  // is not installed or is signed out (red), the computer could not reach the network or the agent reached its
  // limit (amber, with when it resets). The keys that fix it are the screen's own (FailureDetail, PFailure, the card
  // in the thread), from `fixKeys`.
  import type { AgentEntry } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { WK } from '../../words-cards';

  let { e, compact = false, head = true }: { e: AgentEntry; compact?: boolean; head?: boolean } = $props();
  const app = useApp();
  const kind = $derived(e.failureKind);
  const name = $derived(app.agentName(e.agentId));
  const icon = $derived(kind === 'not-installed' ? 'download' : kind === 'signed-out' ? 'log-in' : kind === 'offline' ? 'wifi-off' : 'hourglass');
  const sub = $derived.by(() => {
    if (kind !== 'limit' || !e.resetsAt) return kind ? WK.failSub[kind] : '';
    const left = e.resetsAt - app.now;
    if (left <= 0) return WK.failSub.limit;
    const when = new Date(e.resetsAt).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
    return WK.resets(left, left < 20 * 3600_000 ? when : undefined);
  });
</script>

{#if kind}
  <div class="fixc" class:warm={kind === 'offline' || kind === 'limit'} class:compact role="status">
    <Icon name={icon} size={compact ? 15 : 18} />
    <span class="fxt">{#if head}<b>{WK.fail[kind](name)}</b>{/if}<small class:solo={!head}>{sub}</small></span>
  </div>
{/if}
