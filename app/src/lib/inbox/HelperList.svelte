<script lang="ts">
  import { Dialog } from 'bits-ui';
  import { useApp } from '../state/context';
  import DialogHead from '../ui/DialogHead.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import StateLabel from '../ui/StateLabel.svelte';
  import { STATE_WORDS } from '../words';
  import { WR27L } from '../words-r27-lists';
  import type { ThreadShell } from '../protocol/types';
  import type { helperGroup } from './helper-group';

  let { rows, show, close }: {
    rows: ReturnType<typeof helperGroup<ThreadShell>>['all'];
    show: (helper: ThreadShell) => void;
    close: () => void;
  } = $props();
  const app = useApp();
  let search = $state<HTMLInputElement>();
  let query = $state('');
  const needle = $derived(query.trim().toLowerCase());
  const matches = $derived(needle ? rows.filter(({ helper, kind }) =>
    [helper.title, app.agentName(helper.agentId), STATE_WORDS[kind], WR27L.helperState[kind]]
      .some(word => word.toLowerCase().includes(needle))) : rows);
</script>

<Dialog.Root open onOpenChange={open => !open && close()}>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim helper-scrim" />
    <Dialog.Content class="dialog ask wide helper-list" aria-describedby={undefined}
      onOpenAutoFocus={e => { if (app.layout === 'computer') { e.preventDefault(); search?.focus(); } }}>
      <DialogHead title={WR27L.allHelpers(rows.length)} />
      <input class="field" type="search" bind:this={search} bind:value={query} placeholder={WR27L.searchHelpers}
        aria-label={WR27L.searchHelpers} onkeydown={e => {
          if (e.key === 'Enter' && !e.isComposing && matches.length) {
            e.preventDefault();
            show(matches[0].helper);
          }
        }} />
      {#key needle}
        <div class="results">
          {#each matches as { helper, kind } (helper.id)}
            <button class="r27kid k" data-id={helper.id} onclick={() => show(helper)}>
              <AgentPic agentId={helper.agentId} size={18} />
              <span class="job bidi">{helper.title}<small>{app.agentName(helper.agentId)}</small></span>
              <span class="r27ks"><StateLabel {kind} /></span>
            </button>
          {:else}
            <p role="status">{WR27L.noHelpers}</p>
          {/each}
        </div>
      {/key}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  :global(.dialog.ask.helper-list) {
    display: flex;
    flex-direction: column;
    color: var(--color-tx);
    max-height: min(540px, 80dvh);
  }
  input.field { flex: none; width: 100%; }
  .results { margin-top: 8px; overflow-y: auto; overscroll-behavior: contain; min-height: 0; }
  .results .r27kid { min-height: 48px; }
  .job { overflow-wrap: anywhere; }
  small, p { display: block; color: var(--color-m1); font-size: 12px; }
  p { padding: 16px; text-align: center; }
  :global([data-layout]) input.field { font-size: 16px; }
</style>
