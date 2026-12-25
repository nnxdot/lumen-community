<script lang="ts">
  import { invoke } from '../../../shell/invoke';
  import { activityRequest, sections, message, updated, type Section, type Filters } from './model';
  type Results = { entries: { name: string; date: string; body: string }[]; capped: boolean };
  let { filters, number }: { filters: Filters; number: number } = $props();
  let current = $state<Section>();
  let pending = $state(false);
  let failure = $state('');
  let results = $state.raw<Results>();
  async function open(section: Section) {
    if (pending) return;
    current = section;
    results = undefined;
    failure = '';
    pending = true;
    try {
      results = await invoke<Results>('review_connector', { request: activityRequest(filters, number, section) });
    } catch (error) { failure = message(error); }
    finally { pending = false; }
  }
</script>
<div class="rc-line">
  {#each sections(filters.provider, filters.pulls) as section}
    <button class="btn out k" aria-pressed={current === section} disabled={pending} onclick={() => open(section)}>
      {section === 'files' ? 'Changed files' : 'Comments'}
    </button>
  {/each}
</div>
{#if pending}<p role="status">Loading {current}…</p>
{:else if failure}<p role="alert">{failure}</p>
{:else if results}
  {#each results.entries as entry}
    {#if current === 'files'}
      <details>
        <summary><bdi>{entry.name}</bdi></summary>
        <pre>{entry.body || 'Patch unavailable for this file.'}</pre>
      </details>
    {:else}
      <div class="rc-box">
        <small><bdi>{entry.name || 'Unknown author'}</bdi> {updated(entry.date)}</small>
        <div class="rc-description" dir="auto">{entry.body}</div>
      </div>
    {/if}
  {:else}<p>No {current} to show.</p>{/each}
  {#if results.capped}<small>Showing up to 25 entries from the first page.</small>{/if}
{/if}

<style>
  pre { max-height: 24rem; overflow: auto; max-width: 100%; font-size: .9em; user-select: text; }
  summary { overflow-wrap: anywhere; cursor: pointer; }
</style>
