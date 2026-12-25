<script lang="ts">
  // A thread's terminal on a computer: a pane below the conversation, as tall as it was last left in this thread
  // (dragged by its top edge, or with ↑ and ↓ there), with a tab for each of the thread's terminals, New terminal,
  // Copy, a menu with Paste, Clear and Close, and Hide. Loaded the first time a terminal is opened.
  import { capture, activeTerminal } from '../screens/compose/capture';
  import { onDestroy } from 'svelte';
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import XTerm from './XTerm.svelte';
  import { Terms } from './terms.svelte';
  import { paneHeight, setPaneHeight, showPane } from './pane.svelte';
  import { WT } from '../words-terminal';
  import { paneMotionHere } from '../screens/bar/pane-motion.svelte';
  // Round 27 (item 83): which way it is moving, from its slot.
  const pm = paneMotionHere();

  let { id }: { id: string } = $props();
  const app = useApp();
  // svelte-ignore state_referenced_locally
  const terms = new Terms(app, id, () => showPane(id, false));
  onDestroy(() => terms.destroy());
  let xt: XTerm | undefined = $state();
  let box: HTMLElement | undefined = $state();

  /** The least and the default height; the most is 70% of the detail column. */
  const LEAST = 140;
  // svelte-ignore state_referenced_locally
  let h = $state(paneHeight(id) ?? 280);
  function most() {
    const col = box?.parentElement?.clientHeight ?? 750;
    return Math.max(LEAST, Math.round(col * 0.7));
  }
  const clamp = (v: number) => Math.min(most(), Math.max(LEAST, v));

  let restoreHeight = $state<number | null>(null);
  function toggleSize() {
    if (restoreHeight === null) {
      restoreHeight = h;
      h = most();
    } else {
      h = clamp(restoreHeight);
      restoreHeight = null;
    }
    xt?.focus();
  }
  let drag: { y: number; h: number } | null = null;
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    restoreHeight = null;
    drag = { y: e.clientY, h };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    e.preventDefault();
  }
  function move(e: PointerEvent) {
    if (drag) h = clamp(drag.h + drag.y - e.clientY);
  }
  function up() {
    if (!drag) return;
    drag = null;
    setPaneHeight(id, h);
  }
  function gripKey(e: KeyboardEvent) {
    const d = e.key === 'ArrowUp' ? 20 : e.key === 'ArrowDown' ? -20 : 0;
    if (!d) return;
    e.preventDefault();
    restoreHeight = null;
    h = clamp(h + d);
    setPaneHeight(id, h);
  }

  const cur = $derived(terms.current);
  function copy() {
    const s = xt?.selection();
    if (s) app.copy(s);
    else app.warn(WT.nothingSelected);
  }
  $effect(() => {
    if (app.detail?.id !== id) return;
    return activeTerminal(app.detail.composer, terminal => {
      if (!app.has('terminal') || !terms.list.some(t => t.id === terminal) || !xt) return false;
      void terms.pick(terminal);
      xt.focus();
      return true;
    });
  });
  function addSelection() {
    if (!terms.active) return;
    if (capture(app, id, xt?.selection() ?? '', { terminal: terms.active })) app.say('Added terminal excerpt to the draft');
  }
  async function paste() {
    try {
      const text = await navigator.clipboard.readText();
      if (text) xt?.paste(text);
    } catch {
      app.warn(WT.pasteByKey(app.os));
    }
  }
  function clear() {
    xt?.clear();
    void terms.clear();
    xt?.focus();
  }
  function hide() {
    showPane(id, false);
  }
</script>

<section class="term" bind:this={box} style:height="{h}px" style:--pm-h="{h}px" data-pm={pm?.phase ?? undefined} aria-label={WT.terminal}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="tgrip"
    role="separator"
    aria-orientation="horizontal"
    aria-label={WT.resize}
    aria-valuenow={h}
    aria-valuemin={LEAST}
    tabindex="0"
    data-tip={WT.resize}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onkeydown={gripKey}
  ></div>
  <div class="tbar">
    <div class="ttabs" role="tablist" aria-label={WT.tabs}>
      {#each terms.list as t (t.id)}
        <button class="k" class:on={t.id === terms.active} class:end={!!t.exit} role="tab" aria-selected={t.id === terms.active} data-tip={WT.where(t.cwd)} onclick={() => void terms.pick(t.id)}>{terms.name(t)}</button>
      {/each}
      <button class="ib sm k" aria-label={WT.newTerminal} data-tip={WT.newTerminal} onclick={() => void terms.newTerminal()}><Icon name="plus" size={14} /></button>
    </div>
    <span class="sp"></span>
    {#if cur?.cwd}<span class="term-cwd mono" data-tip={cur.cwd}>{cur.cwd}</span>{/if}
    <button class="ib k" aria-label={restoreHeight === null ? 'Expand terminal' : 'Restore terminal height'} data-tip={restoreHeight === null ? 'Expand terminal' : 'Restore terminal height'} onclick={toggleSize}>
      <Icon name={restoreHeight === null ? 'chevron-up' : 'chevron-down'} size={16} />
    </button>
    <button class="ib k" aria-label={WT.copy} data-tip={WT.copy} onclick={copy}><Icon name="copy" /></button>
    <Menu label={WT.more} tip={WT.more}>
      {#snippet button()}<Icon name="ellipsis" />{/snippet}
      {#if !app.guest}<DropdownMenu.Item class="pi" onSelect={addSelection}>Add selection to draft</DropdownMenu.Item>{/if}
      <DropdownMenu.Item class="pi" onSelect={() => void paste()}>{WT.paste}</DropdownMenu.Item>
      <DropdownMenu.Item class="pi" onSelect={clear}>{WT.clear}</DropdownMenu.Item>
      <DropdownMenu.Separator class="sepr" />
      <DropdownMenu.Item class="pi red" disabled={!cur} onSelect={() => void terms.close()}><Icon name="x" />{WT.close}</DropdownMenu.Item>
    </Menu>
    <button class="ib k" aria-label={WT.hide} data-tip="{WT.hide} {WT.key(app.os)}" onclick={hide}><Icon name="chevron-down" /></button>
  </div>
  <div class="tbody">
    <XTerm bind:this={xt} {terms} os={app.os} onCopy={(s) => app.copy(s)} />
    {#if terms.problem}
      <p class="tnote">{terms.problem}</p>
    {:else if terms.loaded && !cur && !terms.list.length}
      <p class="tnote">{WT.starting}</p>
    {/if}
  </div>
  {#if cur?.exit}
    <div class="tend">
      <span>{WT.ended(cur.exit.code)}</span>
      <span class="sp"></span>
      <button class="btn out k" onclick={() => void terms.newTerminal()}>{WT.newTerminal}</button>
      <button class="btn out k" onclick={() => void terms.close(cur?.id)}>{WT.close}</button>
    </div>
  {/if}
</section>

<style>
  .term:focus-within { box-shadow:inset 0 2px var(--color-acc); }
  .term-cwd { font-size:12px; color:var(--color-m1); direction:rtl; text-align:end; max-width:35%; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
</style>
