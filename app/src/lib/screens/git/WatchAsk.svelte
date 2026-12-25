<script lang="ts">
  // Watch a thread's pull request (PANELS-19, THREAD-48): Lumen looks at its checks and reviews and says in the thread
  // what changed; it can tell the agent, and merge it once it is green. Already watching: what it saw last, and Stop.
  import { useApp } from '../../state/context';
  import Ask from '../Ask.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { age } from '../../time';
  import { WG } from './words-git';

  let { threadId, number, onDone }: { threadId: string; number?: number; onDone: () => void } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(threadId));
  const w = $derived(s?.prWatch);
  const n = $derived(number ?? w?.number ?? s?.pr?.number ?? 0);
  // svelte-ignore state_referenced_locally
  let tell = $state(w?.tellAgent ?? true);
  // svelte-ignore state_referenced_locally
  let merge = $state(w?.mergeWhenGreen ?? false);
  let error = $state<{ lead: string; text: string } | null>(null);
  let busy = $state(false);
  async function set(off = false) {
    busy = true;
    error = null;
    try {
      await app.engine.call('pr.watch', off ? { threadId, off: true } : { threadId, number: n, tellAgent: tell, mergeWhenGreen: merge });
      app.say(off ? WG.watchStop + '.' : WG.watching(n) + '.');
      onDone();
    } catch (e) {
      error = { lead: WG.refused, text: (e as Error)?.message || String(e) };
    } finally {
      busy = false;
    }
  }
</script>

<Ask title={w && w.number === n ? WG.watching(n) : WG.watchAsk(n)} text={WG.watchText} yes={WG.watchKey} {busy} {error} onYes={() => set()} {onDone}>
  <div class="gsw2">
    <button type="button" class="gswitch k" role="checkbox" aria-checked={tell} onclick={() => (tell = !tell)}><span class="gtick" class:on={tell}>{#if tell}<Icon name="check" size={11} />{/if}</span><span><b>{WG.watchTell}</b><small>{WG.watchTellWhy}</small></span></button>
    <button type="button" class="gswitch k" role="checkbox" aria-checked={merge} onclick={() => (merge = !merge)}><span class="gtick" class:on={merge}>{#if merge}<Icon name="check" size={11} />{/if}</span><span><b>{WG.watchMerge}</b><small>{WG.watchMergeWhy}</small></span></button>
  </div>
  {#if w && w.number === n}
    <p class="gsmall">{w.problem ? WG.watchProblem(w.problem) : w.looked ? WG.watchLooked(age(w.looked, app.minute)) : ''} <button type="button" class="lk red k" onclick={() => set(true)}>{WG.watchStop}</button></p>
  {/if}
</Ask>
