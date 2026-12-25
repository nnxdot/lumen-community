<script lang="ts">
  // Round 27 (lane picker, Sam's 72: a right-click in the picker's search "reopens the popup or shows a default right
  // click, both which shouldn't happen"). Lumen's own small menu for the words in the search: Cut, Copy, Paste and
  // Select all, inside the picker (so the picker stays as it is), at the pointer. Esc, a press elsewhere, or a choice
  // closes it and gives the search back its words, selected as they were. Drawn as a pop-up (`.pop`, a theme's hook)
  // from the theme's tokens (r27-picker.css).
  import { onMount, tick } from 'svelte';
  import { WPK } from '../../words-r27-picker';

  let {
    input,
    x,
    y,
    keyboard = true,
    mac,
    byKey = false,
    onClose,
  }: {
    input: HTMLInputElement;
    /** Where it opens, inside the picker. */
    x: number;
    y: number;
    keyboard?: boolean;
    mac: boolean;
    /** Opened by the Menu key or Shift F10: the keyboard starts on its first item. */
    byKey?: boolean;
    onClose: () => void;
  } = $props();
  let el: HTMLElement | null = $state(null);
  // svelte-ignore state_referenced_locally
  const from = input.selectionStart ?? 0;
  // svelte-ignore state_referenced_locally
  const to = input.selectionEnd ?? from;
  const picked = from !== to;
  const key = (k: string) => (mac ? `⌘${k}` : `Ctrl+${k}`);
  /** The search's words changed here: as typing would, so the picker searches them. */
  function put(v: string, caret: number) {
    input.value = v;
    input.dispatchEvent(new Event('input', { bubbles: true }));
    input.setSelectionRange(caret, caret);
  }
  async function done(sel?: [number, number]) {
    onClose();
    await tick();
    input.focus({ preventScroll: true });
    if (sel) input.setSelectionRange(sel[0], sel[1]);
  }
  async function cut() {
    const v = input.value;
    await navigator.clipboard?.writeText(v.slice(from, to)).catch(() => {});
    put(v.slice(0, from) + v.slice(to), from);
    await done([from, from]);
  }
  async function copy() {
    await navigator.clipboard?.writeText(input.value.slice(from, to)).catch(() => {});
    await done([from, to]);
  }
  async function paste() {
    const t = (await navigator.clipboard?.readText().catch(() => '')) ?? '';
    const v = input.value;
    const words = t.replace(/\s+/g, ' ');
    if (words) put(v.slice(0, from) + words + v.slice(to), from + words.length);
    const at = words ? from + words.length : to;
    await done([words ? at : from, at]);
  }
  async function all() {
    await done([0, input.value.length]);
  }
  function keys(e: KeyboardEvent) {
    const items = [...(el?.querySelectorAll<HTMLElement>('[role=menuitem]:not([aria-disabled=true])') ?? [])];
    const i = items.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      return void done([from, to]);
    }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      e.stopPropagation();
      items[(i + (e.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length]?.focus();
    }
    if (e.key === 'Tab') e.preventDefault();
  }
  onMount(() => {
    if (byKey) el?.querySelector<HTMLElement>('[role=menuitem]:not([aria-disabled=true])')?.focus();
    // A press anywhere but on the menu closes it (the picker stays).
    const away = (e: PointerEvent) => {
      if (!el?.contains(e.target as Node)) onClose();
    };
    document.addEventListener('pointerdown', away, true);
    return () => document.removeEventListener('pointerdown', away, true);
  });
</script>

{#snippet item(label: string, k: string, on: boolean, fn: () => void)}
  <!-- Pressed without taking the focus from the search, so its words stay selected. -->
  <button class="pi k" role="menuitem" tabindex="-1" aria-disabled={!on} aria-keyshortcuts={keyboard ? k : undefined} onpointerdown={(e) => e.preventDefault()} onclick={() => on && fn()}>
    <span class="ell">{label}</span><span class="sp"></span>{#if keyboard}<span class="mq">{k}</span>{/if}
  </button>
{/snippet}

<div class="pop mcm" role="menu" tabindex="-1" aria-label={WPK.words} bind:this={el} style:left="{x}px" style:top="{y}px" onkeydown={keys} oncontextmenu={(e) => (e.preventDefault(), e.stopPropagation())}>
  {@render item(WPK.cut, key('X'), picked, cut)}
  {@render item(WPK.copy, key('C'), picked, copy)}
  {@render item(WPK.paste, key('V'), true, paste)}
  <div class="sepr" role="separator"></div>
  {@render item(WPK.selectAll, key('A'), !!input.value, all)}
</div>
