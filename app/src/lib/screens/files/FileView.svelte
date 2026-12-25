<script lang="ts">
  // One file shown alone (PANELS-03, 06, 04, 07): the tree steps aside while it shows, so nothing of the list is ever
  // drawn through it. Code in the app's colours with its line numbers; Markdown read as a reply is (or its source); a
  // picture as a picture, an SVG only after the app's strict reader has written it anew, never as markup that runs; a
  // file that is not text, or too big, says so. The agents' instruction files and Markdown are edited here and saved by
  // the engine over the very file the edit began from: when the agent changed it meanwhile, Keep mine or Reload.
  // Open in its app, Show in Finder or File Explorer and Open in an editor are done by the computer the files are on.
  import { capture, selectedCode } from '../compose/capture';
  import { untrack } from 'svelte';
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Menu from '../../ui/Menu.svelte';
  import FileBadge from '../FileBadge.svelte';
  import Markdown from '../../markdown/Markdown.svelte';
  import CodeView from './CodeView.svelte';
  import { EngineError, type FileRead } from '../../protocol/types';
  import { show, Unshown, type Shown } from '../../media/files';
  import { FilesCtl, INSTRUCTIONS, baseName, dirOf, draftKey, drafts, isMarkdown, isPicture, remember } from './files.svelte';
  import { WF } from './words-files';
  import { keepMode, keptMode } from './kept';
  import { dragRegion } from '../../shell/window.svelte';

  let {
    ctl,
    path,
    touch = false,
    onback,
    onmore,
  }: { ctl: FilesCtl; path: string; touch?: boolean; onback: () => void; onmore?: (acts: Act[]) => void } = $props();
  export type Act = { icon: string; text: string; run: () => void };
  const app = useApp();
  const id = $derived(ctl.id);
  const s = $derived(app.shells.get(id));
  const machine = $derived(app.machine(s?.machineId));
  const here = $derived(!!machine?.self && !app.client);
  const where = $derived(machine?.name ?? 'its computer');

  let read = $state.raw<FileRead | null>(null);
  let missing = $state(false);
  let problem = $state<string | null>(null);
  let picture = $state.raw<Shown | null>(null);
  let dims = $state<[number, number] | null>(null);
  let loading = $state(true);
  let saving = $state(false);
  let failed = $state<string | null>(null);
  let justSaved = $state(false);
  const svg = $derived(/\.svg$/i.test(path));
  const md = $derived(isMarkdown(path));
  // Markdown is read, an SVG is a picture; each may show its source instead. Round 26 (C2): as this file was last
  // left, kept across a restart (kept.ts): its source, or open for typing, which is opened again once it is read.
  // svelte-ignore state_referenced_locally
  const was = keptMode(draftKey(ctl.id, path));
  let mode = $state<'look' | 'source'>(was === 'source' ? 'source' : 'look');
  let restored = $state(was !== 'edit');
  const key = $derived(draftKey(id, path));
  const draft = $derived(drafts.get(key));
  const status = $derived(ctl.changed.get(path)?.status);
  const instruction = $derived(INSTRUCTIONS.includes(path));
  const canEdit = $derived((read?.kind === 'text' && read.editable) || (missing && instruction));
  /** The file moved on since the typing began: Save waits for a choice. */
  const stale = $derived(!!draft && !!read && !!draft.base && draft.base.version !== read.version);
  const staleGone = $derived(!!draft && !!draft.base && missing);
  const dirty = $derived(!!draft && draft.text !== (draft.base?.text ?? null));
  let area: HTMLTextAreaElement | undefined = $state();
  let scroller: HTMLElement | undefined = $state();

  function addSelection() {
    const code = selectedCode(scroller);
    if (!code) return app.warn('Select code from visible, untruncated lines first.');
    if (capture(app, id, code.value, { path, line: code.line })) app.say('Added selected code to the draft');
  }
  async function load() {
    loading = true;
    problem = null;
    missing = false;
    picture = null;
    dims = null;
    try {
      if (isPicture(path) && !(svg && mode === 'source')) {
        try {
          picture = await show(app, id, path);
        } catch (e) {
          problem = e instanceof Unshown && e.why === 'svg' ? WF.svgRefused : e instanceof Unshown && e.why === 'missing' ? WF.noSuchFile : WF.pictureFailed;
        }
      }
      if (!isPicture(path) || (svg && (mode === 'source' || !!draft))) read = await app.engine.call('files.read', { threadId: id, path });
    } catch (e) {
      const nf = e instanceof EngineError && e.code === 'not-found';
      read = null;
      if (nf && instruction) missing = true;
      else problem = nf && status === 'deleted' ? WF.removedHere : e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }
  $effect(() => {
    void path;
    void mode;
    untrack(() => {
      void load();
      remember(s?.projectId ?? id, path);
    });
  });
  // The engine says the folder changed: the file is read again (a draft stays, and says when its file moved on).
  let seen = 0;
  $effect(() => {
    const n = ctl.folders.get(dirOf(path))?.entries;
    void n;
    untrack(() => {
      if (seen++ && !saving) void load();
    });
  });

  function edit(focus = true) {
    if (!canEdit) return;
    drafts.set(key, { base: read && read.kind === 'text' ? read : null, text: read?.text ?? WF.template });
    failed = null;
    if (focus) queueMicrotask(() => area?.focus());
  }
  // Round 26 (C2): left open for typing before a restart: open again once the file is read (not focused, so a
  // phone's keyboard does not jump up by itself). A draft kept from before is already open.
  $effect(() => {
    if (restored || loading) return;
    untrack(() => {
      restored = true;
      if (!drafts.get(key) && canEdit) edit(false);
    });
  });
  // How the file is left now, kept at once: open for typing, its source, or read (the default, not written).
  $effect(() => {
    const left = draft ? 'edit' : mode === 'source' ? 'source' : null;
    if (restored) keepMode(key, left);
  });
  function cancel() {
    drafts.delete(key);
    failed = null;
  }
  function keepMine() {
    const d = drafts.get(key);
    if (!d) return;
    drafts.set(key, { base: read && read.kind === 'text' ? read : null, text: d.text });
  }
  async function save() {
    const d = drafts.get(key);
    if (!d || saving || stale || staleGone) return;
    saving = true;
    failed = null;
    try {
      const r = await app.engine.call('files.write', { threadId: id, path, text: d.text, ...(d.base ? { version: d.base.version } : {}) });
      const now = drafts.get(key);
      read = { kind: 'text', text: d.text, size: d.text.length, version: r.version, path: read?.path ?? `${ctl.root}/${path}`, editable: true };
      missing = false;
      // Typed on while it saved: that stays, as a draft of what was just saved.
      if (!now || now.text === d.text) drafts.delete(key);
      else drafts.set(key, { base: read, text: now.text });
      justSaved = true;
      setTimeout(() => (justSaved = false), 1600);
      if (!dirOf(path) || ctl.folders.has(dirOf(path))) void ctl.load(dirOf(path));
    } catch (e) {
      if (e instanceof EngineError && e.code === 'conflict') {
        // Moved on since: read again, and the stale line asks what to do.
        await load();
      } else failed = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }
  function keydown(e: KeyboardEvent) {
    const mod = app.os === 'mac' ? e.metaKey : e.ctrlKey;
    if (mod && !e.altKey && e.key.toLowerCase() === 's') {
      e.preventDefault();
      void save();
    }
  }

  // On the computer the files are on.
  async function act(how: 'app' | 'reveal' | 'editor', editor?: string) {
    try {
      await ctl.open(how, path, editor);
      if (!here) app.say(how === 'reveal' ? WF.shown(where) : WF.opened(where));
    } catch (e) {
      app.warn(e instanceof Error ? e.message : String(e));
    }
  }
  const acts = $derived.by((): Act[] => {
    const a: Act[] = [];
    if (missing || (problem && !read && !picture)) return a;
    const on = (t: string) => (here || touch ? t : WF.on(t, where));
    if (!svg || here) a.push({ icon: 'external-link', text: on(WF.openApp), run: () => void act('app') });
    a.push({ icon: 'folder-open', text: WF.reveal(machine?.os ?? app.os), run: () => void act('reveal') });
    for (const e of ctl.editors) a.push({ icon: 'square-pen', text: WF.inEditor(e.name), run: () => void act('editor', e.id) });
    if (read?.path || ctl.root) a.push({ icon: 'copy', text: WF.copyPath, run: () => (app.copy(read?.path ?? `${ctl.root}/${path}`), app.say(WF.copied)) });
    return a;
  });
  const crumbDir = $derived(dirOf(path));
  const lineCount = $derived(read?.text ? read.text.replace(/\n$/, '').split('\n').length : 0);
</script>

{#snippet head()}
  {#if touch}
    <div class="pnav fsnav">
      <div class="rowx">
        <button class="rb k" aria-label={WF.backToFiles} onclick={onback}><Icon name="chevron-left" size={19} /></button>
        <!-- Round 24 (item 5): "Unsaved" on a phone and a Fold too, so a draft brought back after a restart says so. -->
        <span class="ttl"><h1 class="ell bidi">{baseName(path)}</h1>{#if dirty || crumbDir}<small class="ell mono bidi">{#if dirty}<span class="fsun">{WF.unsaved}</span>{/if}{crumbDir}</small>{/if}</span>
        <button class="rb k" aria-label={WF.more} onclick={() => onmore?.(acts)}><Icon name="ellipsis" size={19} /></button>
      </div>
    </div>
  {:else}
    <div class="fsbar" data-tauri-drag-region={dragRegion}>
      <button class="ib k" aria-label={WF.backToFiles} data-tip={WF.backToFiles} onclick={onback}><Icon name="arrow-left" /></button>
      <span class="fscrumb ell mono" data-tip={path}>{#if crumbDir}<span class="d">{crumbDir}/</span>{/if}<b>{baseName(path)}</b></span>
      {#if status}<FileBadge {status} />{/if}
      {#if dirty}<span class="fsun">{WF.unsaved}</span>{/if}
      <span class="sp"></span>
      {#if !app.guest && !draft && read?.kind === 'text' && (!md || mode === 'source')}
        <button class="ib k" aria-label="Add selected code to draft" data-tip="Add selected code to draft" onmousedown={e => e.preventDefault()} onclick={addSelection}><Icon name="message-square-text" /></button>
      {/if}
      {#if !draft && acts.length}
        <button class="ib k" aria-label={acts[0].text} data-tip={acts[0].text} onclick={acts[0].run}><Icon name={acts[0].icon} /></button>
      {/if}
      {#if !draft && acts.length > 1}
        <Menu label={WF.more} tip={WF.more}>
          {#snippet button()}<Icon name="ellipsis" />{/snippet}
          {#if !here}<div class="fs-destination ell" title={where}>{WF.destination(where)}</div>{/if}
          {#each acts.slice(1) as a (a.text)}<DropdownMenu.Item class="pi" onSelect={a.run}><Icon name={a.icon} /><span class="ell" title={a.text}>{a.text}</span></DropdownMenu.Item>{/each}
        </Menu>
      {/if}
      {#if draft}
        <button class="btn sm out k" onclick={cancel}>{WF.cancel}</button>
        <button class="btn sm pri k" aria-disabled={saving || stale || staleGone || !dirty} aria-busy={saving} data-tip={WF.saveKey(app.os)} onclick={() => void save()}>{saving ? WF.saving : WF.save}</button>
      {:else if canEdit && !missing}
        <button class="btn sm out k" onclick={() => edit()}><Icon name="pencil" size={14} />{justSaved ? WF.saved : WF.edit}</button>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet seg()}
  {#if (md || svg) && !draft && (read || picture) && !problem}
    <div class="fsseg">
      <span class="seg3" role="radiogroup" aria-label={WF.files}>
        <button class="k" class:on={mode === 'look'} role="radio" aria-checked={mode === 'look'} onclick={() => (mode = 'look')}>{md ? WF.read : 'Picture'}</button>
        <button class="k" class:on={mode === 'source'} role="radio" aria-checked={mode === 'source'} onclick={() => (mode = 'source')}>{WF.source}</button>
      </span>
      {#if svg && picture && mode === 'look' && !touch}<span class="fsnote ell" data-tip={picture.notes.length ? WF.svgNotes(picture.notes) : undefined}>{picture.notes.length ? WF.svgNotes(picture.notes) : WF.svgSafe}</span>{/if}
      {#if md && read && mode === 'source'}<span class="fsnote num">{WF.lines(lineCount)}</span>{/if}
    </div>
  {/if}
{/snippet}

{#if touch}{@render head()}{/if}
<div class="fsfile" class:touch onkeydown={keydown} role="presentation">
  {#if !touch}{@render head()}{/if}
  {#if stale || staleGone}
    <div class="fsstale" role="alert">
      <Icon name="circle-alert" size={15} /><span>{staleGone ? 'This file is not there any more.' : WF.stale}</span>
      <span class="sp"></span>
      {#if stale}<button class="btn sm out k" onclick={keepMine}>{WF.keepMine}</button>{/if}
      <button class="btn sm out k" onclick={() => (cancel(), void load())}>{WF.reload}</button>
    </div>
  {/if}
  {#if failed}<p class="fsfail" role="alert">{failed}</p>{/if}
  {@render seg()}
  <div class="fsbody" bind:this={scroller} class:pad={!draft && md && mode === 'look'}>
    {#if draft}
      <textarea
        class="fsedit mono"
        bind:this={area}
        value={draft.text}
        spellcheck="false"
        autocapitalize="off"
        aria-label={baseName(path)}
        oninput={(e) => drafts.set(key, { base: draft.base, text: (e.currentTarget as HTMLTextAreaElement).value })}
      ></textarea>
    {:else if loading && !read && !picture}
      <p class="fswait">{WF.loading}</p>
    {:else if missing}
      <div class="fsempty">
        <Icon name="file-text" size={22} />
        <b>{WF.missing(baseName(path))}</b>
        <span>{WF.missingHelp(baseName(path))}</span>
        {#if canEdit}<button class="btn pri k" onclick={() => edit()}><Icon name="file-plus" size={15} />{WF.create(baseName(path))}</button>{/if}
      </div>
    {:else if problem && !(svg && read && mode === 'source')}
      <div class="fsempty bad"><Icon name="circle-alert" size={22} /><b>{problem}</b>{#if svg && !here}<span>{WF.svgSafe}</span>{/if}</div>
    {:else if picture && mode === 'look'}
      <figure class="fspic">
        <span class="plate"><img src={picture.url} alt={baseName(path)} onload={(e) => (dims = [(e.currentTarget as HTMLImageElement).naturalWidth, (e.currentTarget as HTMLImageElement).naturalHeight])} /></span>
        {#if dims}<figcaption class="num">{WF.picture(dims[0], dims[1])} · {WF.size(picture.blob.size)}</figcaption>{/if}
        {#if svg && touch}<p class="fspicnote">{picture.notes.length ? WF.svgNotes(picture.notes) : WF.svgSafe}</p>{/if}
      </figure>
    {:else if read?.kind === 'text' && md && mode === 'look'}
      <div class="fsmd"><Markdown text={read.text ?? ''} thread={id} /></div>
    {:else if read?.kind === 'text'}
      <CodeView text={read.text ?? ''} {path} {scroller} />
    {:else if read}
      <div class="fsempty">
        <Icon name="file" size={22} />
        <b>{read.kind === 'big' ? WF.big(WF.size(read.size)) : WF.binary}</b>
        <span>{read.kind === 'big' ? WF.bigHelp : WF.binaryHelp}</span>
        {#if acts.length}<button class="btn out k" onclick={acts[0].run}><Icon name={acts[0].icon} size={15} />{acts[0].text}</button>{/if}
      </div>
    {/if}
  </div>
  {#if touch && (canEdit || draft)}
    <div class="fskeys">
      {#if draft}
        <button class="btn out k" onclick={cancel}>{WF.cancel}</button>
        <button class="btn pri k" aria-disabled={saving || stale || staleGone || !dirty} onclick={() => void save()}>{saving ? WF.saving : WF.save}</button>
      {:else if !missing}
        <button class="btn out k" onclick={() => edit()}><Icon name="pencil" size={15} />{justSaved ? WF.saved : WF.edit}</button>
      {/if}
    </div>
  {/if}
</div>
