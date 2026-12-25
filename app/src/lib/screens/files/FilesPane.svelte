<script lang="ts">
  // The Files panel on a computer (PANELS-03): a pane beside the thread, where Preview opens (one of the two at a
  // time), with the thread list beside it at its width (round 12). Its bar: the thread's folder, Go to File, More (the
  // folder in Finder or File Explorer, in an editor, its path, the thread list back) and Hide. A file opens alone in
  // the pane, the tree stepping aside; Back or Esc returns to the tree where it was. Loaded the first time it is shown.
  import { onDestroy, untrack } from 'svelte';
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Menu from '../../ui/Menu.svelte';
  import Ask from '../Ask.svelte';
  import FileTree from './FileTree.svelte';
  import FileView from './FileView.svelte';
  import { FilesCtl, draftsOf, drafts, draftKey } from './files.svelte';
  import { fs, setFilesWidth, showFiles, goToFile } from './open.svelte';
  import { WF } from './words-files';
  import { dragRegion } from '../../shell/window.svelte';
  import { withMod } from '../../platform';
  import { listLayout, listShown, listSide, listW, toggleList } from '../list-side.svelte';
  import { paneMotionHere } from '../bar/pane-motion.svelte';
  // Round 27 (item 83): which way it is moving, from its slot.
  const pm = paneMotionHere();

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
  let file = $state<string | null>(null);
  // A file asked for from Go to File or a link opens here, alone.
  $effect(() => {
    const a = fs.ask;
    if (a && a.id === id)
      untrack(() => {
        file = a.path;
        fs.ask = null;
      });
  });
  // A pane is open beside the thread: the list makes room for it, and folds only where nothing else fits (round 12,
  // screens/list-side.svelte.ts).
  $effect(() => {
    fs.aside = true;
    return () => {
      fs.aside = false;
    };
  });

  let box: HTMLElement | undefined = $state();
  const LEAST = 320;
  // The person's width once set (remembered on the device); until then a share of the detail, following it as the
  // list narrows, folds or comes back (round 12).
  let mine = $state(untrack(() => fs.w));
  const lay = $derived(listLayout(app));
  const beside = $derived(!listSide.hidden && !listSide.narrow);
  const room = $derived(listW.win - (beside ? lay.w : 0));
  const clamp = (v: number) => Math.min(Math.max(LEAST, Math.round(room * 0.7)), Math.max(LEAST, v));
  // 46% beside the list, 54% of a window the list has left (as Preview).
  const w = $derived(clamp(mine || room * (beside ? 0.46 : 0.54)));
  $effect(() => {
    const det = box?.parentElement;
    if (!det) return;
    det.style.setProperty('--fsw', `${w}px`);
    return () => det.style.removeProperty('--fsw');
  });
  let drag: { x: number; w: number } | null = null;
  let dragging = $state(false);
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    drag = { x: e.clientX, w };
    dragging = true;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    e.preventDefault();
  }
  function move(e: PointerEvent) {
    if (drag) mine = clamp(drag.w + drag.x - e.clientX);
  }
  function up() {
    if (!drag) return;
    drag = null;
    dragging = false;
    setFilesWidth(mine);
  }
  function gripKey(e: KeyboardEvent) {
    const d = e.key === 'ArrowLeft' ? 20 : e.key === 'ArrowRight' ? -20 : 0;
    if (!d) return;
    e.preventDefault();
    mine = clamp(w + d);
    setFilesWidth(mine);
  }

  // Hide asks first when typing in a file is not saved.
  let leaving = $state<string[] | null>(null);
  function hide() {
    const un = draftsOf(id);
    if (un.length) leaving = un;
    else showFiles(id, false);
  }
  function discard() {
    for (const p of leaving ?? []) drafts.delete(draftKey(id, p));
    leaving = null;
    showFiles(id, false);
  }
  // Esc in a file goes back to the tree (in a field it only leaves the field).
  function keydown(e: KeyboardEvent) {
    const t = e.target as HTMLElement | null;
    if (e.key !== 'Escape' || !file || fs.goto || t?.matches('textarea, input') || t?.closest('[role=menu], [role=dialog], [role=alertdialog]')) return;
    // In the pane, or nowhere in particular (the body): not in the conversation's own fields and keys.
    if (t && t !== document.body && !box?.contains(t)) return;
    e.preventDefault();
    e.stopPropagation();
    file = null;
  }

  async function act(how: 'reveal' | 'editor', editor?: string) {
    try {
      await ctl.open(how, '', editor);
      if (!here) app.say(how === 'reveal' ? WF.shown(where) : WF.opened(where));
    } catch (e) {
      app.warn(e instanceof Error ? e.message : String(e));
    }
  }
  const folder = $derived(s?.worktree ? s.worktree.branch : project?.name);
</script>

<svelte:window onkeydowncapture={keydown} />

<aside class="fsw" class:dragging data-pm={pm?.phase ?? undefined} bind:this={box} aria-label={WF.files}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="fsgrip"
    role="separator"
    aria-orientation="vertical"
    aria-label={WF.resize}
    aria-valuenow={w}
    aria-valuemin={LEAST}
    tabindex="0"
    data-tip={WF.resize}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onkeydown={gripKey}
  ><span class="fsknob"></span></div>
  {#if file}
    {#key file}<FileView {ctl} path={file} onback={() => (file = null)} />{/key}
  {:else}
    <div class="fsbar" data-tauri-drag-region={dragRegion}>
      <Icon name="folder" size={15} />
      <span class="fstitle ell"><b>{WF.files}</b>{#if folder}<span class="dot">·</span><span class="mono bidi">{folder}</span>{/if}</span>
      <span class="sp"></span>
      <button class="ib k" aria-label={WF.goTo} data-tip="{WF.goTo} {withMod(app.os, 'P')}" onclick={() => goToFile(app)}><Icon name="search" /></button>
      <Menu label={WF.more} tip={WF.more}>
        {#snippet button()}<Icon name="ellipsis" />{/snippet}
        {#if !here}<div class="fs-destination ell" title={where}>{WF.destination(where)}</div>{/if}
        <DropdownMenu.Item class="pi" onSelect={() => void act('reveal')}><Icon name="folder-open" />{WF.revealFolder(machine?.os ?? app.os)}</DropdownMenu.Item>
        {#each ctl.editors as e (e.id)}<DropdownMenu.Item class="pi" onSelect={() => void act('editor', e.id)}><Icon name="square-pen" /><span class="ell" title={e.name}>{WF.inEditor(e.name)}</span></DropdownMenu.Item>{/each}
        <DropdownMenu.Separator class="sepr" />
        {#if ctl.root}<DropdownMenu.Item class="pi" onSelect={() => (app.copy(ctl.root), app.say(WF.copied))}><Icon name="copy" />{WF.copyPath}</DropdownMenu.Item>{/if}
        <DropdownMenu.Item class="pi" onSelect={() => toggleList(app)}><Icon name="panel-left" />{WF.showList}<span class="sp"></span>{#if listShown()}<Icon name="check" />{/if}</DropdownMenu.Item>
      </Menu>
      <button class="ib k" aria-label={WF.close} data-tip={WF.close} onclick={hide}><Icon name="arrow-right-to-line" /></button>
    </div>
    <FileTree {ctl} onopen={(p) => (file = p)} />
  {/if}
</aside>
{#if leaving}
  <Ask title={WF.leaveAsk(leaving.length, leaving[0])} text={WF.leaveHelp} yes={WF.discard} danger onYes={discard} onDone={() => (leaving = null)} />
{/if}
