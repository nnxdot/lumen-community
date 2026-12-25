<script lang="ts">
  // The Files panel on a phone and on the Fold's right page: a page of its own over the thread (More, Files), Back to
  // return. The nav row says whose folder it is and on which computer, with Go to File and More (the folder shown or
  // opened in an editor on that computer, which does it; the phone says so). A file opens as a page of its own, the
  // tree stepping aside; its Edit and Save sit at the bottom, in reach of a thumb.
  import { onDestroy, untrack, type Component } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import FileTree from './FileTree.svelte';
  import FileView, { type Act } from './FileView.svelte';
  import { FilesCtl } from './files.svelte';
  import { closeFilesPage, fs, goToFile, loadGoto } from './open.svelte';
  import { leave, scrimIn, sheet as sheetAction } from '../../phone/gesture';
  import { WF } from './words-files';
  import { W } from '../../words';

  let { id }: { id: string } = $props();
  const app = useApp();
  // svelte-ignore state_referenced_locally
  const ctl = new FilesCtl(app, id);
  ctl.start();
  onDestroy(() => ctl.destroy());
  const s = $derived(app.shells.get(id));
  const project = $derived(app.project(s?.projectId));
  const machine = $derived(app.machine(s?.machineId));
  const here = $derived(!!machine?.self && !app.client);
  const where = $derived(machine?.name ?? 'its computer');
  $effect(() => {
    const a = fs.ask;
    if (a && a.id === id)
      untrack(() => {
        fs.file = a.path;
        fs.ask = null;
      });
  });
  let acts = $state.raw<Act[] | null>(null);
  let scrim: HTMLElement | undefined = $state();
  async function act(how: 'reveal' | 'editor', editor?: string) {
    try {
      await ctl.open(how, '', editor);
      if (!here) app.say(how === 'reveal' ? WF.shown(where) : WF.opened(where));
    } catch (e) {
      app.warn(e instanceof Error ? e.message : String(e));
    }
  }
  const folderActs = $derived<Act[]>([
    { icon: 'folder-open', text: WF.revealFolder(machine?.os ?? app.os), run: () => void act('reveal') },
    ...ctl.editors.map((e) => ({ icon: 'square-pen', text: WF.inEditor(e.name), run: () => void act('editor', e.id) })),
    ...(ctl.root ? [{ icon: 'copy', text: WF.copyPath, run: () => (app.copy(ctl.root), app.say(WF.copied)) }] : []),
  ]);
  const sub = $derived([s?.worktree?.branch ?? project?.name, machine?.name].filter(Boolean).join(' · '));
  let G = $state.raw<Component<{ id: string }> | null>(null);
  $effect(() => {
    if (fs.goto && !G) void loadGoto().then((c) => (G = c));
  });
  const run = (f: () => void) => {
    acts = null;
    f();
  };
</script>

{#if fs.file}
  {#key fs.file}<FileView {ctl} path={fs.file} touch onback={() => (fs.file = null)} onmore={(a) => (acts = a)} />{/key}
{:else}
  <div class="pnav fsnav">
    <div class="rowx">
      <button class="rb k" aria-label={WF.backToThread} onclick={() => closeFilesPage()}><Icon name="chevron-left" size={19} /></button>
      <span class="ttl"><h1 class="ell">{WF.files}</h1>{#if sub}<small class="ell bidi">{sub}</small>{/if}</span>
      <button class="rb k" aria-label={WF.goTo} onclick={() => goToFile(app)}><Icon name="search" size={19} /></button>
      <button class="rb k" aria-label={WF.more} onclick={() => (acts = folderActs)}><Icon name="ellipsis" size={19} /></button>
    </div>
  </div>
  <div class="fspage"><FileTree {ctl} touch onopen={(p) => (fs.file = p)} /></div>
{/if}

{#if acts}
  <button class="pscrim" bind:this={scrim} aria-label={W.cancel} tabindex="-1" onclick={() => (acts = null)} in:scrimIn out:leave={{ kind: 'scrim' }}></button>
  <div class="sheet fssheet" role="dialog" aria-modal="true" aria-label={WF.files} use:sheetAction={{ onClose: () => (acts = null), scrim: () => scrim }} out:leave={{ kind: 'sheet' }}>
    <span class="grab" aria-hidden="true"></span>
    <h5 class="ell bidi">{fs.file ? fs.file.slice(fs.file.lastIndexOf('/') + 1) : WF.files}</h5>
    <div class="sb">
      {#each acts as a (a.text)}<button class="mrow k" onclick={() => run(a.run)}><Icon name={a.icon} size={15} /><span class="ell">{a.text}</span></button>{/each}
    </div>
    {#if !here}<p class="fssnote">{WF.phoneNote(where)}</p>{/if}
  </div>
{/if}
{#if fs.goto && G}<G {id} />{/if}
