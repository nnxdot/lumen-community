<script lang="ts">
  // A thread's terminal on a phone and on the Fold's right page: a page of its own over the thread, Back to return.
  // The system's keyboard types into it; a row of keys above it gives what a phone keyboard lacks: Esc, Tab, Ctrl
  // (held for the next key) and the arrows. The tabs, when the thread has more than one terminal, are pills under the
  // nav row; More has New terminal, Paste, Clear and Close.
  import { capture } from '../screens/compose/capture';
  import { onDestroy } from 'svelte';
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import XTerm from './XTerm.svelte';
  import { Terms } from './terms.svelte';
  import { closeTerminalPage } from './pane.svelte';
  import { WT } from '../words-terminal';
  import { W } from '../words';

  let { id }: { id: string } = $props();
  const app = useApp();
  // svelte-ignore state_referenced_locally
  const terms = new Terms(app, id, () => closeTerminalPage());
  onDestroy(() => terms.destroy());
  let xt: XTerm | undefined = $state();
  let ctrl = $state(false);
  const cur = $derived(terms.current);
  const s = $derived(app.shells.get(id));

  /** A key of the row: the terminal keeps the focus, so the keyboard stays up. */
  const keep = (e: PointerEvent) => e.preventDefault();
  function press(k: 'esc' | 'tab' | 'up' | 'down' | 'left' | 'right') {
    xt?.key(k);
    ctrl = false;
    xt?.focus();
  }
  function toggleCtrl() {
    ctrl = xt?.holdCtrl() ?? false;
    xt?.focus();
  }
  function addSelection() {
    if (!terms.active) return;
    if (capture(app, id, xt?.selection() ?? '', { terminal: terms.active })) closeTerminalPage();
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
  }
</script>

<div class="pnav tpnav">
  <div class="rowx">
    <button class="rb k" aria-label={WT.back} onclick={() => closeTerminalPage()}><Icon name="chevron-left" size={19} /></button>
    <span class="ttl">
      <h1 class="ell">{cur ? terms.name(cur) : WT.terminal}</h1>
      <small class="ell bidi" class:unt={!s?.title}>{s?.title || W.untitled}</small>
    </span>
    <Menu label={WT.more} tip={WT.more} cls="rb k">
      {#snippet button()}<Icon name="ellipsis" size={19} />{/snippet}
      <DropdownMenu.Item class="pi" onSelect={() => void terms.newTerminal()}><Icon name="plus" />{WT.newTerminal}</DropdownMenu.Item>
      {#if !app.guest}<DropdownMenu.Item class="pi" onSelect={addSelection}>Add selection to draft</DropdownMenu.Item>{/if}
      <DropdownMenu.Item class="pi" onSelect={() => void paste()}>{WT.paste}</DropdownMenu.Item>
      <DropdownMenu.Item class="pi" onSelect={clear}>{WT.clear}</DropdownMenu.Item>
      <DropdownMenu.Separator class="sepr" />
      <DropdownMenu.Item class="pi red" disabled={!cur} onSelect={() => void terms.close()}><Icon name="x" />{WT.close}</DropdownMenu.Item>
    </Menu>
  </div>
  {#if terms.list.length > 1}
    <div class="ptabs" role="tablist" aria-label={WT.tabs}>
      {#each terms.list as t (t.id)}
        <button class="k" class:on={t.id === terms.active} role="tab" aria-selected={t.id === terms.active} onclick={() => void terms.pick(t.id)}>{terms.name(t)}</button>
      {/each}
    </div>
  {/if}
</div>
<div class="tpage" class:tabs2={terms.list.length > 1}>
  <div class="tbody">
    <XTerm bind:this={xt} {terms} os={app.os} fontSize={13} onCtrl={(on) => (ctrl = on)} onCopy={(t) => app.copy(t)} />
    {#if terms.problem}<p class="tnote">{terms.problem}</p>{/if}
  </div>
  {#if cur?.exit}
    <div class="tend">
      <span>{WT.ended(cur.exit.code)}</span>
      <span class="sp"></span>
      <button class="btn out k" onclick={() => void terms.newTerminal()}>{WT.newTerminal}</button>
    </div>
  {:else}
    <div class="tkeys" role="toolbar" aria-label={WT.keys}>
      <button class="k" onpointerdown={keep} onclick={() => press('esc')}>{WT.esc}</button>
      <button class="k" onpointerdown={keep} onclick={() => press('tab')}>{WT.tabKey}</button>
      <button class="k" class:on={ctrl} aria-pressed={ctrl} aria-label={ctrl ? WT.ctrlOn : WT.ctrl} onpointerdown={keep} onclick={toggleCtrl}>{WT.ctrl}</button>
      <span class="sp"></span>
      <button class="k ar" aria-label={WT.left} onpointerdown={keep} onclick={() => press('left')}><Icon name="arrow-left" size={18} /></button>
      <button class="k ar" aria-label={WT.up} onpointerdown={keep} onclick={() => press('up')}><Icon name="arrow-up" size={18} /></button>
      <button class="k ar dn" aria-label={WT.down} onpointerdown={keep} onclick={() => press('down')}><Icon name="arrow-up" size={18} /></button>
      <button class="k ar" aria-label={WT.right} onpointerdown={keep} onclick={() => press('right')}><Icon name="arrow-right" size={18} /></button>
    </div>
  {/if}
</div>
