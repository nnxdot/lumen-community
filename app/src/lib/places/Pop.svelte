<script lang="ts">
  // Round 10 (lane r10-list): the small pop-up the list's own keys open (the project picker, the machines list, the
  // usage card), loaded with the first of them. Drawn as the app's menus (.pop: the pop-up ground, radius 12, the
  // menus' shadow), placed against its key: under it (`below`) or over it (`above`), its start or end lined up with
  // the key's, kept 8 px inside the window and never taller than the window allows (its list scrolls). Esc and a
  // press outside close it and focus goes back to the key; the arrow keys, Home and End move through its items
  // ([role=menuitem] and its radios) from the find field or an item; Tab leaves it and closes it.
  // Round 26 (lane pop, Sam's 23): it grows out of its key (its transform origin is the key's centre) and goes back
  // toward it when it closes (the .pop rules' `data-state` animations, styles/inbox.css), taking no clicks and no keys
  // on its way out; a key's press or Esc, reduced motion and Effects Off as every pop-up (styles/r12-dialogs.css).
  // Round 26 (Sam's 46): a menu opened from inside it (a device's, a project's) keeps it open, and a press in that
  // menu is not a press outside it (ui/pop-press.ts).
  import { onMount, type Snippet } from 'svelte';
  import { pressOutside } from '../ui/pop-press';

  let {
    anchor,
    label,
    place = 'below',
    align = 'end',
    width,
    onClose,
    children,
    focusFirst = true,
    cls = '',
  }: { anchor: HTMLElement; label: string; place?: 'below' | 'above'; align?: 'start' | 'end'; width: number; onClose: () => void; children: Snippet; focusFirst?: boolean; cls?: string } = $props();

  let box: HTMLDivElement | undefined = $state();
  let pos = $state({ left: 0, top: 0, maxh: 400 });
  /** The key's centre across the pop-up, from its left edge (px), where it grows from and goes back to. */
  let ox = $state(0);
  /** On its way out: it answers nothing any more. */
  let gone = false;

  function placeIt() {
    const r = anchor.getBoundingClientRect();
    const w = Math.min(width, innerWidth - 16);
    let left = align === 'end' ? r.right - w : r.left;
    left = Math.max(8, Math.min(innerWidth - 8 - w, left));
    ox = Math.max(0, Math.min(w, r.left + r.width / 2 - left));
    if (place === 'below') pos = { left, top: r.bottom + 6, maxh: innerHeight - r.bottom - 14 };
    else pos = { left, top: -1, maxh: r.top - 16 };
  }
  placeIt();
  const items = () => [...(box?.querySelectorAll<HTMLElement>('[role^=menuitem]:not([aria-disabled=true]), input') ?? [])].filter((x) => x.getClientRects().length);
  function key(e: KeyboardEvent) {
    if (gone) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      return close();
    }
    // A form inside (Add a project's typed path) keeps its own keys.
    if ((e.target as Element).closest('form')) return;
    if (e.key === 'Tab') {
      // The usage popup has a details button and a separate filter switch.
      if (box?.classList.contains('pl-usepop')) {
        const keys = [...box.querySelectorAll('button:not(:disabled)')];
        const next = keys.indexOf(document.activeElement as HTMLButtonElement) + (e.shiftKey ? -1 : 1);
        if (keys[next]) return;
      }
      return close(false);
    }
    const list = items();
    const i = list.indexOf(document.activeElement as HTMLElement);
    let j = -1;
    if (e.key === 'ArrowDown') j = i < 0 ? 0 : Math.min(list.length - 1, i + 1);
    else if (e.key === 'ArrowUp') j = i <= 0 ? 0 : i - 1;
    else if (e.key === 'Home' && !(document.activeElement instanceof HTMLInputElement)) j = 0;
    else if (e.key === 'End' && !(document.activeElement instanceof HTMLInputElement)) j = list.length - 1;
    if (j < 0) return;
    e.preventDefault();
    e.stopPropagation();
    list[j]?.focus();
    list[j]?.scrollIntoView({ block: 'nearest' });
  }
  function close(back = true) {
    if (gone) return;
    onClose();
    if (back && anchor.isConnected) anchor.focus({ preventScroll: true });
  }
  onMount(() => {
    const down = (e: PointerEvent) => {
      if (gone) return;
      if (box && pressOutside(e.target, box, anchor)) close(false);
    };
    const resize = () => placeIt();
    document.addEventListener('pointerdown', down, true);
    window.addEventListener('resize', resize);
    // The first item, or else the first key (the usage card's), or the pop-up itself.
    if (focusFirst) queueMicrotask(() => (items()[0] ?? box?.querySelector<HTMLElement>('button, [tabindex]:not([tabindex="-1"])') ?? box)?.focus({ preventScroll: true }));
    else box?.focus({ preventScroll: true });
    return () => {
      document.removeEventListener('pointerdown', down, true);
      window.removeEventListener('resize', resize);
    };
  });
  /** Its way out: the closing animation its stylesheet gives (none after a key, under reduced motion a fade), for as
   *  long as that runs. */
  function away(node: HTMLElement) {
    // Asked each time it closes (Svelte keeps a transition's plain answer, so a pop-up that was opened again on its
    // way out would close the second time as it did the first, without these lines).
    return () => {
      gone = true;
      node.inert = true;
      node.dataset.state = 'closed';
      const cs = getComputedStyle(node);
      const ms = cs.animationName === 'none' ? 0 : Math.max(...cs.animationDuration.split(',').map((d) => parseFloat(d) * (d.trim().endsWith('ms') ? 1 : 1000)));
      return { duration: Number.isFinite(ms) ? ms : 0 };
    };
  }
  /** Its way in. Also when its key is pressed again while it is on its way out: Svelte then keeps this element and
   *  stops its way out, so it must answer again (it stayed closed and deaf, with its key saying open: found by the
   *  checks before build 17). The opening motion is the stylesheet's, from `data-state`. */
  function arrive(node: HTMLElement) {
    const back = gone;
    gone = false;
    node.inert = false;
    node.dataset.state = 'open';
    if (back) {
      placeIt();
      queueMicrotask(() => (focusFirst ? (items()[0] ?? box) : box)?.focus({ preventScroll: true }));
    }
    return { duration: 0 };
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="pop pl-pop {cls}"
  role="dialog"
  aria-label={label}
  tabindex="-1"
  bind:this={box}
  data-state="open"
  in:arrive|global
  out:away|global
  onkeydown={key}
  style:transform-origin="{ox}px {place === 'below' ? '-6px' : 'calc(100% + 8px)'}"
  style:left="{pos.left}px"
  style:top={place === 'below' ? `${pos.top}px` : undefined}
  style:bottom={place === 'above' ? `${innerHeight - anchor.getBoundingClientRect().top + 8}px` : undefined}
  style:width="{Math.min(width, innerWidth - 16)}px"
  style:max-height="{Math.max(160, pos.maxh)}px"
>
  {@render children()}
</div>
