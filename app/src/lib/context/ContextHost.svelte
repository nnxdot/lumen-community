<script lang="ts">
  // Lumen's own right-click menu (POLISH.md 64), loaded when it first opens. By a pointer or a key it is a raised
  // menu at the pointer (or at the focused item), drawn as the app's other menus with Bits UI's behaviour: arrow
  // keys, Home, End, a typed letter, Esc and a press outside; an item with choices (Try again with) lists them under
  // its heading. By a finger it is a small sheet from the bottom with 44 px rows. It closes on choosing, on Esc,
  // outside and on a wheel's scroll, and the focus goes back to the item. What it offers is items.ts's; the dialogs
  // an item asks with are drawn here.
  import { tick, untrack } from 'svelte';
  import DialogHead from '../ui/DialogHead.svelte';
  import { AlertDialog, DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Kbd from '../ui/Kbd.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import Prompt from '../screens/Prompt.svelte';
  import DeleteDialog from '../screens/DeleteDialog.svelte';
  import Ask from '../screens/Ask.svelte';
  import Retained from '../screens/thread/Retained.svelte';
  import NoteDialog from '../screens/memory/NoteDialog.svelte';
  import '../ui/icons-more';
  import { menuChord } from './shortcuts';
  import { byKey } from '../ui/input';
  import { leave, scrimIn, sheet as sheetAction } from '../phone/gesture';
  import { ctx, ctxSheet, type Opening } from './open.svelte';
  import { decide, menuFor, type Act, type Ask as AskOf, type Entry } from './items';
  import HeldHead from './HeldHead.svelte';
  import { WF } from '../words-filing';
  import { renameFolder, setFolder, toggleTag } from '../filing/actions';
  import { splitReply, withReply } from '../state/inline-reply';
  import { editResend, undoTo } from '../state/work.svelte';
  import { startsTurn } from '../undo/key.svelte';
  import { remember } from '../state/memory.svelte';
  import { W } from '../words';
  import { WW } from '../words-work';
  import { WM } from '../words-memory';
  import { WS } from '../words-settings';
  import { WPA } from '../screens/files/words-paths';
  import { runPath } from '../screens/files/path-open';

  const app = useApp();
  let at = $state.raw<Opening | null>(null);
  let title = $state('');
  let items = $state.raw<Entry[]>([]);
  let pop = $state(false);
  let sheet = $state(false);
  let still = $state(false);
  /** The sheet's sub-menus, opened in place of its list. */
  let stack = $state.raw<Act[]>([]);
  let dlg = $state.raw<AskOf | null>(null);
  let text = $state('');
  let removeOpen = $state(false);
  let scrim: HTMLButtonElement | undefined = $state();
  let sheetEl: HTMLDivElement | undefined = $state();
  let anchor = $state.raw<{ getBoundingClientRect: () => DOMRect } | null>(null);
  /** Round 9 (drawing p9): the thread a finger's sheet is for, drawn at its top. */
  let held = $state<string | null>(null);
  let away = false;
  let n = $state(0);

  $effect(() => {
    const o = ctx.at;
    if (o) untrack(() => show(o));
  });
  // The sheet's being open, for Android's Back (app.back closes it first).
  $effect(() => {
    ctx.sheet = sheet;
  });
  ctxSheet.close = () => closeSheet();
  function show(o: Opening) {
    ctx.at = null;
    const m = menuFor(app, o, (a) => ask(a));
    pop = false;
    sheet = false;
    stack = [];
    if (!m) return;
    n++;
    at = o;
    title = m.title;
    items = m.items;
    held = m.held ?? null;
    away = false;
    const r = new DOMRect(o.x, o.y, 0, 0);
    anchor = { getBoundingClientRect: () => r };
    still = o.key || byKey();
    // A tick later, so a menu open now closes first and its own focus return does not take this one's.
    queueMicrotask(() => {
      if (o.touch) {
        sheet = true;
        queueMicrotask(() => sheetEl?.focus({ preventScroll: true }));
      } else {
        pop = true;
        // A menu with no trigger of Bits UI's own is not focused by it: by a key, the first item takes the focus at
        // once; by a pointer the menu does, and an arrow reaches the first.
        void tick().then(() => {
          const m = document.querySelector<HTMLElement>('.pop.cxm');
          (o.key ? m?.querySelector<HTMLElement>('[role=menuitem]') : m)?.focus({ preventScroll: true });
        });
      }
    });
  }
  /** Back to the item: what had the focus when the menu opened, or the item itself. */
  function refocus() {
    const o = at;
    if (!o || away) return;
    const b = o.back?.isConnected && (o.el.contains(o.back) || o.back === o.el) ? o.back : o.el.matches('button, [tabindex]') ? o.el : o.el.querySelector<HTMLElement>('button, [tabindex]');
    if (b?.isConnected) b.focus({ preventScroll: true });
  }
  function ask(a: AskOf) {
    dlg = a;
    if (a.k === 'edit') text = splitReply(a.text).text;
    if (a.k === 'premove') removeOpen = true;
  }
  function done(again = true) {
    dlg = null;
    removeOpen = false;
    if (again) queueMicrotask(refocus);
  }
  function choose(it: Act) {
    if (it.disabled) return;
    if (it.sub) {
      stack = [...stack, it];
      // Its choices take the list's place; the focus goes to the first (the back row), as arrow keys expect.
      void tick().then(() => document.querySelector<HTMLElement>(`${pop ? '.cxm' : '.cxs'} [role=menuitem]`)?.focus());
      return;
    }
    // An item that opens something else takes the focus there; the rest give it back to the item.
    away = !!it.away;
    const fromSheet = sheet;
    pop = false;
    sheet = false;
    void it.run?.();
    // The popover gives the focus back as it closes (onCloseAutoFocus); the sheet here, unless the item asked first.
    if (fromSheet) queueMicrotask(() => !dlg && refocus());
  }
  // Closes on the person's scroll: a wheel turned outside it (a press outside is Bits UI's, and a finger's sheet has
  // its scrim). A scroll of the app's own, as a reply being written keeping the end in view, leaves it open.
  $effect(() => {
    if (!pop && !sheet) return;
    const onWheel = (e: Event) => {
      if (e.target instanceof Element && (sheetEl?.contains(e.target) || e.target.closest('[role=menu]'))) return;
      pop = false;
      sheet = false;
    };
    const o = { capture: true, passive: true };
    addEventListener('wheel', onWheel, o);
    return () => removeEventListener('wheel', onWheel, o);
  });
  function closeSheet() {
    sheet = false;
    stack = [];
    if (!dlg) queueMicrotask(refocus);
  }
  const cur = $derived(stack.length ? (stack.at(-1)!.sub ?? []) : items);
  // The sheet's keys, as a menu's: arrows, Home, End, a typed letter, Esc.
  function sheetKeys(e: KeyboardEvent) {
    const rows = [...(sheetEl?.querySelectorAll<HTMLElement>('[role=menuitem]') ?? [])];
    const i = rows.indexOf(document.activeElement as HTMLElement);
    let to = -1;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      return stack.length ? void (stack = stack.slice(0, -1)) : closeSheet();
    }
    if (e.key === 'ArrowDown') to = (i + 1) % rows.length;
    else if (e.key === 'ArrowUp') to = (i - 1 + rows.length) % rows.length;
    else if (e.key === 'Home') to = 0;
    else if (e.key === 'End') to = rows.length - 1;
    else if (e.key.length === 1 && /\S/.test(e.key)) {
      const c = e.key.toLowerCase();
      const from = rows.slice(i + 1).concat(rows.slice(0, i + 1));
      const hit = from.find((r) => (r.textContent ?? '').trim().toLowerCase().startsWith(c));
      to = hit ? rows.indexOf(hit) : -1;
    } else return;
    e.preventDefault();
    if (to >= 0) rows[to]?.focus();
  }
  $effect(() => {
    if (!pop) return;
    const shortcut = (e: KeyboardEvent) => {
      if (e.defaultPrevented || !(e.target instanceof Element) || !e.target.closest('.cxm')) return;
      const chord = menuChord(e, app.os);
      if (!chord) return;
      const item = cur.find((it): it is Act => it !== 'sep' && it.chord === chord && !it.disabled);
      if (!item) return;
      e.preventDefault();
      e.stopPropagation();
      choose(item);
    };
    window.addEventListener('keydown', shortcut, true);
    return () => window.removeEventListener('keydown', shortcut, true);
  });
  const keysOf = (it: Act) => it.keys ?? [];
</script>

{#snippet face(it: Act)}
  {#if it.agent}<AgentPic agentId={it.agent} size={15} />{:else if it.icon}<Icon name={it.icon} />{/if}
{/snippet}

<!-- Each opening is a menu of its own: one opened while the last is still leaving would otherwise not open. -->
{#key n}
<DropdownMenu.Root bind:open={pop} onOpenChange={(o) => { if (!o) stack = []; }}>
  <DropdownMenu.Portal>
    <DropdownMenu.Content
      class={still ? 'pop cxm still' : 'pop cxm'}
      customAnchor={anchor}
      side="bottom"
      align="start"
      sideOffset={2}
      collisionPadding={8}
      loop
      aria-label={title}
      onCloseAutoFocus={(e) => {
        e.preventDefault();
        if (!dlg) refocus();
      }}
    >
      <!-- Sam: "all those models should be collapsed inside, like Try again with >". An item with choices opens them in
           place of the list (as the phone's sheet does), with a back row: no Bits UI sub-menu, so the first script
           stays as it was. -->
      {#if stack.length}
        <DropdownMenu.Item class="pi" onSelect={(e) => { e.preventDefault(); stack = stack.slice(0, -1); }}><Icon name="chevron-left" /><span class="ell">{stack.at(-1)?.label}</span></DropdownMenu.Item>
        <DropdownMenu.Separator class="sepr" />
      {/if}
      {#each cur as it, i (i)}
        {#if it === 'sep'}
          <DropdownMenu.Separator class="sepr" />
        {:else if it.sub}
          <DropdownMenu.Item class="pi" aria-haspopup="menu" onSelect={(e) => { e.preventDefault(); choose(it); }}>{@render face(it)}<span class="ell">{it.label}</span><span class="sp"></span><Icon name="chevron-right" size={14} /></DropdownMenu.Item>
        {:else}
          <DropdownMenu.Item class={it.red ? 'pi red' : 'pi'} disabled={it.disabled} aria-keyshortcuts={it.chord} data-tip={it.tip} onSelect={() => choose(it)}>
            {@render face(it)}<span class="ell">{it.label}</span>{#if it.keys?.length}<span class="cx-keys">{#each keysOf(it) as k (k)}<Kbd {k} cap />{/each}</span>{/if}
          </DropdownMenu.Item>
        {/if}
      {/each}
    </DropdownMenu.Content>
  </DropdownMenu.Portal>
</DropdownMenu.Root>
{/key}

{#if sheet}
  <button class="cxscrim" bind:this={scrim} aria-label={W.cancel} tabindex="-1" onclick={closeSheet} in:scrimIn out:leave={{ kind: 'scrim' }}></button>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="cxs" role="menu" tabindex="-1" aria-label={title} bind:this={sheetEl} use:sheetAction={{ onClose: closeSheet, scrim: () => scrim, back: false }} out:leave={{ kind: 'sheet' }} onkeydown={sheetKeys}>
    <span class="grab" aria-hidden="true"></span>
    {#if held && !stack.length}
      <HeldHead id={held} onAnswer={(allow) => { const id = held!; closeSheet(); away = true; void decide(app, id, allow); }} />
    {/if}
    {#if stack.length}
      <button class="cxr k" role="menuitem" onclick={() => (stack = stack.slice(0, -1))}><Icon name="chevron-left" size={18} /><span class="ell">{stack.at(-1)?.label}</span></button>
      <div class="cxsep" role="separator"></div>
    {/if}
    {#each cur as it, i (i)}
      {#if it === 'sep'}
        <div class="cxsep" role="separator"></div>
      {:else}
        <button class="cxr k" class:red={it.red} role="menuitem" aria-disabled={it.disabled} aria-haspopup={it.sub ? 'menu' : undefined} onclick={() => choose(it)}>
          {#if it.agent}<AgentPic agentId={it.agent} size={18} />{:else if it.icon}<Icon name={it.icon} size={18} />{/if}
          <span class="ell">{it.label}{#if it.disabled && it.tip}<small>{it.tip}</small>{/if}</span>
          {#if it.sub}<Icon name="chevron-right" size={18} />{/if}
        </button>
      {/if}
    {/each}
  </div>
{/if}

{#if dlg?.k === 'tag'}
  {@const id = dlg.id}
  <Prompt title={WF.newTag} action={W.add} placeholder={WF.tagHint} onDone={(v) => { const x = id; done(); if (v?.trim()) void toggleTag(app, x, v); }} />
{:else if dlg?.k === 'folder'}
  {@const id = dlg.id}
  <Prompt title={WF.newFolder} action={W.add} placeholder={WF.folderHint} onDone={(v) => { const x = id; done(); if (v?.trim()) void setFolder(app, x, v); }} />
{:else if dlg?.k === 'frename'}
  {@const d = dlg}
  <Prompt title={WF.renameFolder} value={d.name} onDone={(v) => { done(); if (v?.trim() && v.trim() !== d.name) void renameFolder(app, d.pid, d.name, v); }} />
{:else if dlg?.k === 'fremove'}
  {@const d = dlg}
  {@const n = [...app.shells.values()].filter((s) => s.projectId === d.pid && s.folder === d.name).length}
  <Ask title={`${WF.removeFolder}?`} text={WF.removeFolderText(n)} yes={WF.removeFolder} danger onYes={() => { done(); void renameFolder(app, d.pid, d.name, ''); }} onDone={() => done()} />
{:else if dlg?.k === 'run'}
  <!-- Round 16 (ghlinks): a program a reply names, run only after this, which names it and where it runs. -->
  {@const d = dlg}
  <Ask title={WPA.runAsk(d.name)} text={WPA.runText(d.path, app.machine(app.shells.get(d.tid)?.machineId)?.name ?? app.machineName)} yes={WPA.runKey} danger onYes={() => { const { tid, path } = d; done(); runPath(app, tid, path); }} onDone={() => done()} />
{:else if dlg?.k === 'rename'}
  {@const id = dlg.id}
  <Prompt title={W.renameThread} value={app.shells.get(id)?.title ?? ''} onDone={(v) => { const x = id; done(); if (v !== null) void app.rename(x, v); }} />
{:else if dlg?.k === 'delete'}
  {@const id = dlg.id}
  <DeleteDialog onDone={(yes) => { const x = id; done(!yes); if (yes) void app.remove(x); }} />
{:else if dlg?.k === 'prename'}
  {@const id = dlg.id}
  <Prompt title={W.renameProject} value={app.project(id)?.name ?? ''} onDone={(v) => { const x = id; done(); if (v !== null && v.trim()) void app.renameProject(x, v.trim()); }} />
{:else if dlg?.k === 'undo'}
  {@const d = dlg}
  <Ask title={WW.undoAsk} text={WW.undoText(app.agentName(app.shells.get(d.id)?.agentId))} yes={WW.undoKey} onYes={() => { const { id, eid } = d; done(); void undoTo(app, id, eid); }} onDone={() => done()} />
{:else if dlg?.k === 'undoTurn'}
  {@const d = dlg}
  {@const es = d && app.detail?.id === d.id ? app.detail.entries : []}
  {@const u = d ? es.find((x) => x.id === d.eid) : undefined}
  {#if d && u && startsTurn(u)}
    {#await import('../undo/UndoTurnAsk.svelte') then M}<M.default id={d.id} prompt={u} entries={es} onDone={() => done()} />{/await}
  {/if}
{:else if dlg?.k === 'edit'}
  {@const d = dlg}
  <Ask title={WW.editTitle} text={WW.editText} yes={WW.editKey} wide disabled={!text.trim()} onYes={async () => { const { id, eid } = d; if (await editResend(app, id, eid, withReply(text.trim(), splitReply(d.text).reply))) done(false); }} onDone={() => done()}>
    <Retained id={d.id} before={d.eid} />
    <textarea class="field area bidi" bind:value={text} rows="5" aria-label={WW.editTitle}></textarea>
  </Ask>
{:else if dlg?.k === 'note'}
  {@const d = dlg}
  {@const id = d.id}
  <NoteDialog title={WM.rememberIn(app.project(app.shells.get(id)?.projectId)?.name ?? '')} value={d.text} onSave={(t) => remember(app, id, t)} onDone={() => done()} />
{/if}
<AlertDialog.Root bind:open={removeOpen} onOpenChange={(o) => !o && dlg?.k === 'premove' && done()}>
  <AlertDialog.Portal>
    <AlertDialog.Overlay class="scrim" />
    <AlertDialog.Content class="dialog">
      <DialogHead alert title={WS.removeAsk(dlg?.k === 'premove' ? (app.project(dlg.id)?.name ?? '') : '')} onClose={() => done()} />
      <AlertDialog.Description>{WS.removeText}</AlertDialog.Description>
      <div class="row">
        <AlertDialog.Cancel class="btn out k">{W.cancel}</AlertDialog.Cancel>
        <AlertDialog.Action class="btn danger k" onclick={() => { const d = dlg; done(false); if (d?.k === 'premove') void app.removeProject(d.id); }}>{W.removeProject}</AlertDialog.Action>
      </div>
    </AlertDialog.Content>
  </AlertDialog.Portal>
</AlertDialog.Root>
