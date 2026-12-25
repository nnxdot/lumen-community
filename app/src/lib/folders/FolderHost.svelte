<script lang="ts">
  // Round 28 (lane folders, Sam's 105): the folders' dialogs, drawn by the list (ListColumn on a computer, PList on a
  // phone and the Fold; where both are drawn, the first one only): a new folder's name, a folder's new name, its icon.
  import { onDestroy } from 'svelte';
  import { useApp } from '../state/context';
  import Prompt from '../screens/Prompt.svelte';
  import IconSheet from './IconSheet.svelte';
  import { W } from '../words';
  import { WFD } from '../words-r28-folders';
  import { ask, foldersOf, makeFolder, newName, renameFolder } from './store.svelte';
  import { hosts } from './hosts.svelte';

  const app = useApp();
  const me = hosts.take();
  onDestroy(() => hosts.give(me));
  const a = $derived(hosts.first() === me ? ask.v : null);
  const f = $derived(a && a.k !== 'make' ? foldersOf(app).find((x) => x.id === a.fid) : undefined);
  const done = () => (ask.v = null);
</script>

{#if a?.k === 'make'}
  {@const ids = a.ids}
  {@const at = a.at}
  <!-- Build 19.1 (item 125): what the answer needs is read before done() clears the ask; read after, the block's
       consts are worked out again from a null ask and throw, and the list round this host fails with them. -->
  <Prompt title={WFD.nameTitle} value={newName()} action={WFD.make} onDone={(v) => { const these = ids, where = at; done(); if (v !== null) void makeFolder(app, these, v, { open: true, at: where }).then((id) => id && app.say(WFD.made(foldersOf(app).find((x) => x.id === id)?.name ?? ''))); }} />
{:else if a?.k === 'rename' && f}
  {@const fid = f.id}
  <Prompt title={WFD.renameTitle} value={f.name} action={W.rename} onDone={(v) => { const which = fid; done(); if (v?.trim()) void renameFolder(app, which, v); }} />
{:else if a?.k === 'icon' && f}
  <IconSheet folder={f} onDone={done} />
{/if}
