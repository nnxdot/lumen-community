<script lang="ts" module>
  import type { ThreadShell } from '../protocol/types';
  import type { ThreadState } from '../state/buckets';
  /** A thread's state for the chips: a thread marked done is ready or failed no more; one that works or waits still is. */
  export function stateOf(s: ThreadShell): ThreadState | null {
    if (s.run === 'working') return 'working';
    const k = s.attention.kind;
    if (k === 'request' || k === 'question') return 'waiting';
    if (s.done) return null;
    if (k === 'review') return 'ready';
    if (k === 'failure' || s.run === 'failed') return 'failed';
    return null;
  }
</script>

<script lang="ts">
  // The Threads list's state chips after All (POLISH.md 39, lane A): one for each state that has threads, with its
  // count: Working with the working dot (round 14, lane solar: still, the working teal with its halo), Waiting amber, Ready green, Failed red. A chip pressed
  // again goes back to All. The choice is kept while the app is open (app.threadState); a chosen state whose threads
  // have all moved on keeps its chip, so the person can see it is empty and leave it. On a computer, a phone and the
  // Fold (there they sit in the tab pills' row).
  import { useApp } from '../state/context';
  import { W, n0 } from '../words';
  import { WL } from '../words-lists';

  const app = useApp();
  app.stateOf = stateOf;
  const STATES: [ThreadState, string][] = [
    ['working', WL.stWorking],
    ['waiting', WL.stWaiting],
    ['ready', WL.stReady],
    ['failed', WL.stFailed],
  ];
  // How many threads of the list (its project or machine filter applied) are in each state.
  // Round 23: the shells read through peekShells (one dependency, not one on each shell); the filter passes() reads
  // read here.
  const counts = $derived.by(() => {
    const all = app.all;
    void app.filter;
    return app.peekShells(() => {
      const n: Record<ThreadState, number> = { working: 0, waiting: 0, ready: 0, failed: 0 };
      for (const id of all) {
        if (!app.passes(id)) continue;
        const k = stateOf(app.shells.get(id)!);
        if (k) n[k]++;
      }
      return n;
    });
  });
  const pick = (k: ThreadState) => (app.threadState = app.threadState === k ? null : k);
</script>

{#each STATES as [k, label] (k)}
  {#if counts[k] || app.threadState === k}
    <button class="k" class:on={app.threadState === k} aria-pressed={app.threadState === k} data-tip="{WL.byState} {label.toLowerCase()}" onclick={() => pick(k)}>
      {#if k === 'working'}<i class="sdot wdot" aria-hidden="true"></i>{:else}<i class="sdot {k}" aria-hidden="true"></i>{/if}{label}{' '}<span class="c">{n0(counts[k])}</span>
    </button>
  {/if}
{/each}
