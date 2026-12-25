<script lang="ts">
  // The notes an agent offered at the end of a reply (MEMORY.md): each with Save, Edit and Dismiss.
  // Nothing reaches the memory until the person saves it; a saved or dismissed offer says so in one line.
  import type { AgentEntry, MemoryOffer } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import ThreadArt from '../../ui/ThreadArt.svelte';
  import '../../ui/thread-note.css';
  import Icon from '../../ui/Icon.svelte';
  import NoteDialog from './NoteDialog.svelte';
  import { answerOffer, openMemory } from '../../state/memory.svelte';
  import { WM } from '../../words-memory';

  let { id, e }: { id: string; e: AgentEntry } = $props();
  const app = useApp();
  const project = $derived(app.project(app.shells.get(id)?.projectId));
  const offers = $derived(e.offers ?? []);
  const lastSaved = $derived(offers.findLast((o) => o.state === 'saved'));
  const name = $derived(app.agentName(e.agentId));
  let busy = $state<string | null>(null);
  let editing = $state<MemoryOffer | null>(null);
  async function answer(o: MemoryOffer, save: boolean, text?: string) {
    busy = o.id;
    try {
      return await answerOffer(app, id, e.id, o.id, save, text);
    } finally {
      busy = null;
    }
  }
</script>

{#if offers.length}
  <div class="offers" role="group" aria-label={WM.offersHead(name, offers.length)}>
    {#each offers as o (o.id)}
      <div class="ofr thread-note" class:dismissed={o.state === 'dismissed'}>
        <div class="oh note-head">
          <span class="note-art"><ThreadArt kind="memory" /></span>
          <div class="note-label">
            <strong>{WM.menuItem}</strong>
            <div class="note-meta">
              {#if o.state !== 'offered'}
                <span data-thread={id} data-confirmation={o.state === 'saved' ? o.id : undefined} class="ost" class:ok={o.state === 'saved'} role="status">
                  {#if o.state === 'saved'}<Icon name="check" size={14} />{WM.offerSaved}{:else}{WM.offerDismissed}{/if}
                </span>
                {#if project}<span aria-hidden="true">·</span>{/if}
              {/if}
              {#if project}<bdi class="ell" title={project.name}>{project.name}</bdi>{/if}
            </div>
          </div>
          {#if o.state === 'offered'}
            <div class="ok2 note-actions">
              <div class="note-tools">
                <button class="btn pri k" aria-disabled={busy === o.id} onclick={() => answer(o, true)}>{WM.saveOffer}</button>
                <button class="btn k" aria-disabled={busy === o.id} onclick={() => (editing = o)}>{WM.editOffer}</button>
              </div>
              <button class="btn note-close k" data-tip={WM.dismiss} aria-disabled={busy === o.id} onclick={() => answer(o, false)}>
                <Icon name="x" size={17} /><span class="sr">{WM.dismiss}</span>
              </button>
            </div>
          {:else if project && o.id === lastSaved?.id}
            <div class="memory-result note-actions">
              <div class="note-tools">
                <button class="btn lk k" onclick={() => project && openMemory(app, project.id)}>{WM.viewNotes}<Icon name="chevron-right" size={14} /></button>
              </div>
            </div>
          {/if}
        </div>
        <p class="ot bidi">{o.text}</p>
      </div>
    {/each}
  </div>
{/if}
{#if editing}
  {@const o = editing}
  <NoteDialog title={WM.editTitle} value={o.text} onSave={(text) => answer(o, true, text)} onDone={() => (editing = null)} />
{/if}
