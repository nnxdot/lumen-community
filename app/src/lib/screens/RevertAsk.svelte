<script lang="ts">
  // Revert, asked first (PANELS-01): what goes back, that a copy is kept, and git's own words when it refuses.
  import { useApp } from '../state/context';
  import Ask from './Ask.svelte';
  import { navFor, nameOf } from '../review/nav.svelte';
  import type { ReviewView } from '../state/review.svelte';
  import { WRG } from '../words-review';

  let { rv }: { rv: ReviewView } = $props();
  const app = useApp();
  const nav = $derived(navFor(app, rv));
  const a = $derived(nav.asking);
  const f = $derived(a ? rv.files.get(a.path) : undefined);
  let busy = $state(false);
  let error = $state<{ lead: string; text: string } | null>(null);
  async function yes() {
    if (!a || busy) return;
    busy = true;
    error = null;
    const r = await nav.revert(a);
    busy = false;
    if (r.ok) nav.asking = null;
    else error = { lead: WRG.revertFailed, text: r.text };
  }
</script>

{#if a}
  <Ask
    title={a.hunk ? WRG.revertAskHunk : WRG.revertAskFile(nameOf(a.path))}
    text={a.hunk ? WRG.revertTextHunk : WRG.revertTextFile(f?.file.status ?? 'modified')}
    yes={WRG.revert}
    danger
    {busy}
    {error}
    wide={!!error}
    onYes={yes}
    onDone={() => {
      nav.asking = null;
      error = null;
    }}
  >
    {#if a.hunk}<pre class="rva mono">{a.path}{'\n'}{a.hunk.header}</pre>{:else}<pre class="rva mono">{a.path}</pre>{/if}
  </Ask>
{/if}
