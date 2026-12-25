<script lang="ts">
  // Round 28 (lane folders, Sam's 105, pick 5): a folder's icon, from Lumen's own icons (so a theme's icons draw it), or
  // her own picture; the theme's icon back with one press. Changed at any time, as an agent may change it too.
  import { Dialog } from 'bits-ui';
  import { useApp } from '../state/context';
  import DialogHead from '../ui/DialogHead.svelte';
  import Icon from '../ui/Icon.svelte';
  import { WFD } from '../words-r28-folders';
  import type { ThreadFolder } from '../protocol/types-folders';
  import { lookOf, setLook, shrinkPicture } from './store.svelte';
  import './folders.css';

  let { folder, onDone }: { folder: ThreadFolder; onDone: () => void } = $props();
  const app = useApp();
  let open = $state(true);
  let input: HTMLInputElement | undefined = $state();
  // Lumen's own icons that read as a folder's kind of thing (every one is in Lumen's tables, with a 9x9 glyph).
  const ICONS = ['folder', 'folder-open', 'star', 'bookmark', 'tag', 'book-open', 'zap', 'globe', 'layers', 'pj-code', 'pj-app', 'pj-box', 'pj-server', 'pj-sun', 'terminal', 'bot', 'git-branch', 'shield', 'image', 'camera', 'calendar-clock', 'bell', 'hash', 'users', 'monitor', 'smartphone', 'archive', 'lock', 'key-round', 's-sparkles', 'inbox', 'message-square'];
  const now = $derived(folder.picture ? null : (folder.icon ?? null));
  function close() {
    open = false;
    onDone();
  }
  // Round 29 (Sam's 131, "folder icon cant be changed"): which folder is read before close(). Closing clears the ask
  // (FolderHost's done()), which takes this sheet away and its `folder` with it: read after, `folder.id` threw inside
  // the async call and nothing was saved. The same fault as 125's name dialog.
  async function pick(icon: string | null) {
    const fid = folder.id;
    close();
    await setLook(app, fid, { icon, picture: null });
  }
  async function picture(e: Event) {
    const fid = folder.id;
    const el = e.currentTarget as HTMLInputElement;
    const file = el.files?.[0];
    // The file is let go of by the field before the sheet closes: the sheet's way out draws a copy of it with what its
    // fields hold (ui/pop-motion.ts), and a file field that holds a file can't be copied (the page erred).
    el.value = '';
    if (!file) return;
    const d = await shrinkPicture(file);
    if (!d) return app.warn(WFD.pictureUnread);
    close();
    await setLook(app, fid, { picture: d });
  }
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && onDone()}>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim" />
    <Dialog.Content class="dialog r28icd" aria-describedby={undefined}>
      <DialogHead title={WFD.iconTitle} />
      <div class="r28ics" role="group" aria-label={WFD.iconTitle}>
        {#each ICONS as i (i)}
          <button type="button" class="k" class:on={now === i} aria-pressed={now === i} aria-label={i} onclick={() => pick(i)}><Icon name={i} size={20} /></button>
        {/each}
      </div>
      {#if folder.picture}<div class="r28icp"><img src={folder.picture} alt="" />{WFD.folder}</div>{/if}
      <input bind:this={input} type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden onchange={picture} />
      <div class="r28ick">
        {#if folder.picture}<button type="button" class="btn out k" onclick={() => pick(folder.icon ?? null)}>{WFD.removePicture}</button>{/if}
        <button type="button" class="btn out k" disabled={!folder.icon && !folder.picture} onclick={() => pick(null)}><Icon name={lookOf({}).icon} size={15} />{WFD.themeIcon}</button>
        <button type="button" class="btn pri k" onclick={() => input?.click()}><Icon name="image" size={15} />{WFD.usePicture}</button>
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
