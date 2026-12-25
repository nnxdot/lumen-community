<script lang="ts">
  // The top of an imported thread's More menu (IMPORT.md): where it came from and when, whether the next message
  // carries its session on or starts one told of it, and the folder it ran in where that is not its project's. A line,
  // not an item; a rule under it. Loaded with the menu, only for an imported thread.
  import './import.css';
  import { DropdownMenu } from 'bits-ui';
  import Icon from '../ui/Icon.svelte';
  import type { ThreadShell } from '../protocol/types';
  import { WI } from './words-import';

  let { shell }: { shell: ThreadShell } = $props();
  const m = $derived(shell.imported!);
  const when = $derived(new Date(m.at).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' }));
</script>

<div class="impfrom" role="none" data-imported={m.app}>
  <Icon name="download" size={14} />
  <span><b>{WI.from(m.app)} · {when}</b><span>{m.resumable ? WI.carriesOn : WI.briefed}</span>{#if m.folder}<span class="mono">{WI.ranIn(m.folder)}</span>{/if}</span>
</div>
<DropdownMenu.Separator class="sepr" />
