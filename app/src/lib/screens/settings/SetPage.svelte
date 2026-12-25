<script lang="ts">
  // r12-settings (UI-RULES.md, "Dialogs and pages"): a flow inside Settings. On a computer, in Settings' pop-up, it is
  // a page that takes the right side: a round Back key and its title where the section's name was, Close at the right,
  // its body below; the section's own rows are kept under it, out of reach, and come back as they were. Esc and Back
  // close it; the keyboard starts on its first field (or Back) and goes back where it was after. Anywhere else (a
  // phone's or a Fold's Settings, or the main window) it is the dialog it was: Bits UI's, on a scrim over the whole
  // window, centred, the keyboard kept inside.
  import { onDestroy, onMount, tick, type Snippet } from 'svelte';
  import { Dialog, Portal } from 'bits-ui';
  import Icon from '../../ui/Icon.svelte';
  import { useApp } from '../../state/context';
  import { pageId, setPagesHere } from './set-pages.svelte';
  import { WR12 } from './words-r12-set';
  import { WS } from '../../words-settings';
  import './set-page.css';

  let {
    title,
    onClose,
    children,
    cls = '',
    dlg = 'dialog',
    lead,
    fill = false,
    scrollDialog = false,
  }: {
    title: string;
    onClose: () => void;
    children: Snippet;
    /** The page's own class (and the dialog's, beside `dlg`). */
    cls?: string;
    /** The dialog's classes where it stays a dialog. */
    dlg?: string;
    /** One line under the title. */
    lead?: string;
    /** As a page, the body does not scroll as one: the flow's own part scrolls and its foot stays at the page's foot. */
    fill?: boolean;
    /** Keep an accessible close control above a long standalone form. */
    scrollDialog?: boolean;
  } = $props();
  const app = useApp();
  const pages = setPagesHere();
  // A page only in Settings' pop-up on a computer.
  const asPage = !!pages?.host && app.layout === 'computer';
  const id = pageId();
  const hid = `spg-${id}`;
  let el: HTMLDivElement | undefined = $state();
  let closed = false;
  let open = $state(true);
  const before = typeof document !== 'undefined' && document.activeElement instanceof HTMLElement ? document.activeElement : null;
  const section = $derived(app.settingsTab ? (WS.tabs as Record<string, string>)[app.settingsTab === 'memory' ? 'projects' : app.settingsTab] : '');

  function close() {
    if (closed) return;
    closed = true;
    open = false;
    onClose();
  }
  onMount(() => {
    if (!asPage || !pages) return;
    pages.open.push({ id, close });
    void tick().then(() => {
      const first = el?.querySelector<HTMLElement>('[data-autofocus], .spbody input:not([type=hidden]):not([disabled]), .spbody textarea');
      (first ?? el?.querySelector<HTMLElement>('.spback'))?.focus({ preventScroll: true });
      el?.querySelector('.spbody')?.scrollTo({ top: 0 });
    });
  });
  onDestroy(() => {
    if (!asPage || !pages) return;
    const i = pages.open.findIndex((p) => p.id === id);
    if (i >= 0) pages.open.splice(i, 1);
    // A page closed by a section picked at the left, or by Settings closing, is closed for its owner too.
    if (!closed) {
      closed = true;
      onClose();
    }
    if (before?.isConnected && !before.closest('[inert]')) before.focus({ preventScroll: true });
    else document.querySelector<HTMLElement>('#set-pane')?.focus({ preventScroll: true });
  });
</script>

{#if asPage && pages?.host}
  <Portal to={pages.host}>
    <div class="spage {cls}" role="group" aria-labelledby={hid} bind:this={el}>
      <div class="sphead">
        <button type="button" class="btn cls k spback" aria-label={section ? WR12.back(section) : WR12.backShort} data-tip="{section ? WR12.back(section) : WR12.backShort}|Esc" onclick={close}><Icon name="chevron-left" size={16} /></button>
        <div class="spt">
          <h3 id={hid} class="bidi">{title}</h3>
          {#if lead}<p>{lead}</p>{/if}
        </div>
        <button type="button" class="btn cls k scls" aria-label={WR12.close} data-tip="{WS.close}|Esc" onclick={() => pages.closeAll()}><Icon name="x" size={16} /></button>
      </div>
      <div class="spbody db sett" class:scrolls={!fill} class:spfill={fill}><div class="in">{@render children()}</div></div>
    </div>
  </Portal>
{:else}
  <Dialog.Root bind:open onOpenChange={(o) => !o && close()}>
    <Dialog.Portal>
      <Dialog.Overlay class="scrim" />
      <Dialog.Content class="{dlg} {cls}{scrollDialog ? ' sp-scroll-dialog' : ''}" aria-describedby={undefined}>
        {#if scrollDialog}
          <div class="sp-dialog-heading">
            <Dialog.Title level={2} class="bidi">{title}</Dialog.Title>
            <button type="button" class="ib k" aria-label={WS.close} onclick={close}><Icon name="x" size={18} /></button>
          </div>
          <!-- The scroll region itself must accept keyboard scrolling before a field is focused. -->
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <div class="sp-dialog-scroll" role="region" aria-label={title} tabindex="0">
            {#if lead}<p>{lead}</p>{/if}
            {@render children()}
          </div>
        {:else}
          <Dialog.Title level={2} class="bidi">{title}</Dialog.Title>
          {#if lead}<p>{lead}</p>{/if}
          {@render children()}
        {/if}
      </Dialog.Content>
    </Dialog.Portal>
  </Dialog.Root>
{/if}
