<script lang="ts" module>
  // Round 26 (lane pop): a dialog's origin at its key and every pop-up's way out (Sam's 23, ui/pop-motion.ts), and the
  // window's bars staying the window's over a dialog's scrim (21, ui/window-band.ts), started with the first menu on
  // the page, which comes with the first screen.
  import { installPopMotion } from './pop-motion';
  import { installWindowBand } from './window-band';
  installPopMotion();
  installWindowBand();
</script>

<script lang="ts">
  // A menu that drops from a button: Bits UI's behaviour (focus, arrow keys, Esc, outside press),
  // drawn as the Inbox popover. No default radius, shadow, colour or size of its own survives.
  import { DropdownMenu } from 'bits-ui';
  import type { Snippet } from 'svelte';
  import { MenuPop } from '../state/lazy.svelte';

  let {
    label,
    tip,
    cls = 'ib k',
    button,
    children,
    align = 'end',
    open = $bindable(false),
    disabled = false,
    popCls = '',
  }: { label: string; tip?: string; cls?: string; button: Snippet; children: Snippet; align?: 'start' | 'end' | 'center'; open?: boolean; disabled?: boolean; popCls?: string } = $props();
  // Round 17, lane fix: the pop-up's own code (ui/MenuPop.svelte) comes when the menu first opens, or is pressed or
  // focused, or right after the first screen is drawn (lazy.svelte.ts); until then the menu is its key and its state.
  $effect(() => {
    if (open) void MenuPop.get();
  });
  const Pop = $derived(MenuPop.c);
</script>

<DropdownMenu.Root bind:open>
  <DropdownMenu.Trigger class={cls} aria-label={label} data-tip={open ? undefined : tip} {disabled} onpointerenter={() => void MenuPop.get()} onfocus={() => void MenuPop.get()}>
    {@render button()}
  </DropdownMenu.Trigger>
  {#if Pop}<Pop {align} {popCls} {children} />{/if}
</DropdownMenu.Root>
