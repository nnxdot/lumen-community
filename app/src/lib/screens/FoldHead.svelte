<script lang="ts">
  // Round 9 (SHELL-01, 08): a heading of the Threads list that folds, a project's folder or the Archived group, on
  // every surface. Its own menu (a folder's) renames or removes it. Loaded when the list first has one.
  // Round 28 (Sam's 122): its chevron at its right end, as every fold's in the lists (fold-head-r28.css).
  import Icon from '../ui/Icon.svelte';
  import { n0 } from '../words';
  import './fold-head-r28.css';

  let { label, n, open, pid, phone = false, onToggle }: { label: string; n: number; open: boolean; pid?: string; phone?: boolean; onToggle: () => void } = $props();
</script>

<button class="gh fold k" class:shut={!open} aria-expanded={open} data-cx={pid ? `g:${pid}:${label}` : undefined} onclick={onToggle}>
  <Icon name={pid ? 'folder' : 'archive'} size={phone ? 16 : 15} /><span class="ell bidi">{label}</span><span class="gn">{n0(n)}</span><Icon name="chevron-down" size={phone ? 15 : 14} class="fch fend" />
</button>
