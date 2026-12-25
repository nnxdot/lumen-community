<script lang="ts">
  import { WB } from '../words-r26-boat';
  import { useApp } from '../state/context';
  import type { BoatMethods, BoatSandbox } from '../protocol/types-boat';
  import { boatOf } from './store.svelte';
  import { currentStep, displayCommand, progress } from './activity';

  let { sb, threadId }: { sb: BoatSandbox; threadId: string } = $props();
  const app = useApp();
  const st = boatOf(app);
  const id = $derived(sb.id);
  const local = $derived(app.detail?.id === threadId && app.detail.loaded ? app.detail : null);
  const step = $derived(local && currentStep(local.entries, st.s?.steps[threadId], sb));
  let remote = $state.raw<BoatMethods['addon.boat.activity']['reply']>({});

  // The current thread already streams. Elsewhere ask only about this expanded,
  // active sandbox. Never subscribe to the full thread or poll in the background.
  $effect(() => {
    const sandbox = id, thread = threadId;
    remote = {};
    if (local || app.status !== 'open' || !st.shown) return;
    let gone = false, pending = false;
    let timer: ReturnType<typeof setTimeout>;
    async function read() {
      clearTimeout(timer);
      if (gone || pending || document.hidden) return;
      pending = true;
      try {
        const result = await st.activity(sandbox, thread);
        if (!gone) {
          remote = result;
          if (!document.hidden) timer = setTimeout(read, 3000);
        }
      } catch {
        // Older engines lack this method. The linked thread still opens.
        if (!gone) remote = {};
      } finally {
        pending = false;
      }
    }
    void read();
    document.addEventListener('visibilitychange', read);
    return () => {
      gone = true;
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', read);
    };
  });

  const command = $derived(local ? step?.command : remote.command);
  const amount = $derived(progress(local ? step?.output?.at(-1) : remote.line));
</script>

{#if command}
  <span class="bt-command">
    <code class="bidi">{displayCommand(command)}</code>
    {#if amount}<span>{amount.label}</span>{:else}<span>{WB.running}</span>{/if}
  </span>
  {#if amount}
    <span class="bt-track" role="progressbar" aria-label={amount.label} aria-valuenow={amount.percent} aria-valuemin={0} aria-valuemax={100}><i style:width="{amount.percent}%"></i></span>
  {/if}
{/if}
