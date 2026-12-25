<script lang="ts">
  // Approve, ask for changes, or merge a pull request (PANELS-18), asked first: what goes to GitHub, the words that go
  // with it (needed to ask for changes), and for a merge how (squash by default). GitHub's own words when it refuses.
  import { useApp } from '../../state/context';
  import Ask from '../Ask.svelte';
  import type { PrPage } from '../../protocol/types-github';
  import { repoOf, type Repo } from './repo.svelte';
  import { WG } from './words-git';

  let { pr, what, onDone, onActed, repo }: { pr: PrPage; what: 'approve' | 'request-changes' | 'merge'; onDone: () => void; onActed: () => void; repo?: Repo } = $props();
  const app = useApp();
  // svelte-ignore state_referenced_locally
  const r = repo ?? repoOf(app);
  let body = $state('');
  let method = $state<'squash' | 'merge' | 'rebase'>('squash');
  let error = $state<{ lead: string; text: string } | null>(null);
  let busy = $state(false);
  const need = $derived(what === 'request-changes' && !body.trim());
  async function yes() {
    busy = true;
    error = null;
    try {
      await app.engine.call('gh.prAct', { ...r.place, number: pr.number, action: what, ...(body.trim() ? { body: body.trim() } : {}), ...(what === 'merge' ? { method } : {}) });
      app.say(WG.done[what]);
      void r.load('prs', true);
      onActed();
      onDone();
    } catch (e) {
      error = { lead: WG.refused, text: (e as Error)?.message || String(e) };
    } finally {
      busy = false;
    }
  }
  const title = $derived(what === 'approve' ? WG.approveAsk(pr.number) : what === 'merge' ? WG.mergeAsk(pr.number) : WG.requestChangesAsk);
  const text = $derived(what === 'approve' ? WG.approveText : what === 'merge' ? WG.mergeText(pr.head, pr.base) : WG.requestChangesText);
  const yesWord = $derived(what === 'approve' ? WG.approve : what === 'merge' ? WG.mergeHow[method] : WG.requestChanges);
</script>

<Ask {title} {text} yes={yesWord} {busy} disabled={need} why={need ? WG.needed : undefined} {error} onYes={yes} {onDone}>
  {#if what === 'merge'}
    <div class="seg3 gmseg" role="radiogroup" aria-label={WG.mergeKey}>
      {#each ['squash', 'merge', 'rebase'] as const as m (m)}
        <button type="button" class="k" class:on={method === m} role="radio" aria-checked={method === m} onclick={() => (method = m)}>{WG.mergeShort[m]}</button>
      {/each}
    </div>
  {:else}
    <label class="gfield"><span>{what === 'approve' ? WG.optional : WG.needed}</span><textarea class="field" rows="3" bind:value={body}></textarea></label>
  {/if}
</Ask>
