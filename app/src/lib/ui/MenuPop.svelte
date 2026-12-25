<script lang="ts">
  // Round 17, lane fix: Menu.svelte's pop-up (Bits UI's floating layer, focus scope, outside press and scroll lock,
  // with Floating UI), loaded when a menu first opens or once the page is idle, so it is not in the first script.
  import { DropdownMenu } from 'bits-ui';
  import type { Snippet } from 'svelte';
  import { byKey } from './input';

  let { align, popCls, children }: { align: 'start' | 'end' | 'center'; popCls: string; children: Snippet } = $props();
</script>

<DropdownMenu.Portal>
  <DropdownMenu.Content class={(byKey() ? 'pop still' : 'pop') + (popCls ? ' ' + popCls : '')} sideOffset={4} {align} collisionPadding={8} loop>
    {@render children()}
  </DropdownMenu.Content>
</DropdownMenu.Portal>
