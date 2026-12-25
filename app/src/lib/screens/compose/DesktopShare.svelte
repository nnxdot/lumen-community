<script lang="ts">
  import { Dialog } from 'bits-ui';
  import DialogHead from '../../ui/DialogHead.svelte';
  import { useApp } from '../../state/context';
  import { attach, work } from '../../state/work.svelte';
  import { addToDraft, currentThread, decodeShare, desktopShare, fileBytes, type Offer, type Reviewed } from './desktop-share.svelte';

  let { offer }: { offer: Offer } = $props();
  const app = useApp();
  const inbox = desktopShare(app);
  // The parent keys this dialog by offer id. A late read can never fill another review.
  // svelte-ignore state_referenced_locally
  let reviewed = $state.raw<Reviewed | null>(offer.paths.length ? null : { text: offer.text, files: [] });
  let loading = $state(false);
  let failed = $state(false);
  const thread = $derived(currentThread(app));
  const unavailable = $derived(!!reviewed?.files.length && !app.has('attachments'));
  const full = $derived(thread && (work(app).drafts.get(thread.id)?.length ?? 0) + (reviewed?.files.length ?? 0) > 10);

  function close() {
    if (inbox.offer !== offer) return;
    inbox.offer = null;
    if (offer.paths.length && !reviewed && !loading && !failed) void fileBytes(offer.id, true).catch(() => {});
  }
  async function review() {
    loading = true;
    try {
      reviewed = decodeShare(offer.paths, await fileBytes(offer.id));
    } catch {
      failed = true;
    } finally {
      loading = false;
    }
  }
  function accept(current: boolean) {
    if (inbox.offer !== offer || !reviewed || (current && full)) return;
    if (addToDraft(app, reviewed, current, attach)) close();
  }
</script>

<Dialog.Root open onOpenChange={open => { if (!open) close(); }}>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim" />
    <Dialog.Content class="dialog ask" aria-describedby={undefined}>
      <DialogHead title="Review shared items" />
      {#if app.guest}
        <p>Guests can’t add shared items.</p>
      {:else if failed}
        <p role="alert">Couldn’t read these files. Choose local images, PDFs, UTF-8 text or web shortcuts up to 20 MB total.</p>
      {:else if reviewed}
        <p>Adding to a draft won’t send a message.</p>
        {#if reviewed.text}<pre dir="auto">{reviewed.text}</pre>{/if}
        {#each reviewed.files as file}
          <p><bdi>{file.name}</bdi> · {Math.ceil(file.size / 1024)} KB</p>
        {/each}
        {#if unavailable}<p>This connection doesn’t support attachments.</p>{/if}
      {:else}
        <p>Review reads these files locally. Only continue if you recognize them.</p>
        {#each offer.paths as path}<p><bdi>{path}</bdi></p>{/each}
      {/if}
      <div class="row">
        <button class="btn out k" onclick={close}>Cancel</button>
        {#if !app.guest && !failed}
          {#if !reviewed}
            <button class="btn pri k" disabled={loading} onclick={review}>{loading ? 'Reading…' : 'Review files'}</button>
          {:else if !unavailable}
            {#if thread}<button class="btn out k" disabled={app.creating || !!full} onclick={() => accept(true)}>Add to current</button>{/if}
            <button class="btn pri k" disabled={app.creating} onclick={() => accept(false)}>New draft</button>
          {/if}
        {/if}
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  pre { max-height: 45dvh; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; padding: 10px; background: var(--color-key-soft); border-radius: var(--radius-8); }
  p { overflow-wrap: anywhere; }
  .row { flex-wrap: wrap; }
</style>
