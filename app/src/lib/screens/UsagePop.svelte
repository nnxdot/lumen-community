<script lang="ts">
  // The full usage view on a computer: a pop-over beside the sidebar's usage card, or under the top of the window when
  // the sidebar is hidden (opened from the command menu). Esc and a click outside close it; focus goes back to what
  // opened it. Loaded when first opened (state/usage.svelte.ts).
  import { Popover } from 'bits-ui';
  import UsageView from './UsageView.svelte';
  import { closeUsage, usageOpener, usagePop } from '../state/usage.svelte';

  // Round 10: the list's foot holds the usage marks (places/ListFoot.svelte); the view opens over them.
  const card = document.querySelector<HTMLElement>('.pl-foot .pl-use');
  // Without the card, a point near the top of the window, in its middle.
  let box: HTMLElement | null = $state(null);
  const anchor = card ?? { getBoundingClientRect: () => new DOMRect(window.innerWidth / 2, 56, 0, 0) };
</script>

<Popover.Root bind:open={() => usagePop.open, (v) => !v && closeUsage()}>
  <Popover.Portal>
    <Popover.Content
      class="pop uvpop"
      role="dialog"
      customAnchor={anchor}
      side={card ? 'top' : 'bottom'}
      align={card ? 'start' : 'center'}
      sideOffset={8}
      collisionPadding={8}
      aria-labelledby="uv-title"
      tabindex={-1}
      bind:ref={box}
      onOpenAutoFocus={(e) => {
        // The view itself takes focus, so a click does not light a ring on its first key; Tab goes on into it.
        e.preventDefault();
        box?.focus();
      }}
      onCloseAutoFocus={(e) => {
        e.preventDefault();
        const o = usageOpener();
        if (o?.isConnected) o.focus();
        else card?.focus();
      }}
    >
      <UsageView titleId="uv-title" />
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>
