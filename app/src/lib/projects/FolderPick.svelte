<script lang="ts">
  // Adding a project on another computer of the set (SET.md): that computer's folders, browsed from here through the
  // link (set.folders), and the one picked added there (project.add with its machineId). A project belongs to the
  // computer its folder is on.
  // Round 26 (item 9): the rows were solid grey bars in every look. They were devices/AddThere's `.ti`, and the
  // Spending page's stylesheet (screens/spend/spend-r13.css, loaded once Spending has been open) paints every `.ti` on
  // the page with `--color-m1` as a legend's swatch. The picker is now the projects lane's own, and each row says its
  // own ground: the pop-up's, with the text colour, a hover, the keyboard's ring, and the folder she came up from
  // chosen. The classes `.there`, `.tp`, `.cm` and `.ti` are kept for checks/r6link.mjs.
  // Round 26 (C7): the engine lists a link to a folder as a folder now (set/door.rs), and she can type or paste a path
  // (`~` is her home folder there) to go straight to it. The field is outside `.tp`, whose keys the check presses.
  import { tick } from 'svelte';
  import Ask from '../screens/Ask.svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import type { SetFolders } from '../protocol/types';
  import { W } from '../words';
  import { WSETD } from '../devices/words-set-devices';
  import { WR26P } from '../words-r26-projects';

  // onAdded (round 22): told the project added, before onDone (New thread chooses it).
  let { machineId, name, onAdded, onDone }: { machineId: string; name: string; onAdded?: (projectId: string) => void; onDone: () => void } = $props();
  const app = useApp();
  let at = $state<SetFolders | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  /** The folder she came up from, chosen in the list of its parent. */
  let from = $state('');
  let list = $state<HTMLElement | null>(null);
  /** A path she typed or pasted. */
  let typed = $state('');
  async function go(path?: string, up = false) {
    error = null;
    const was = at?.path ?? '';
    try {
      at = await app.engine.call('set.folders', { machineId, ...(path ? { path } : {}) });
      from = up ? was : '';
      typed = '';
      await tick();
      const on = list?.querySelector<HTMLElement>('.ti.on');
      if (on) on.scrollIntoView({ block: 'nearest' });
      else if (list) list.scrollTop = 0;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  void go();
  async function add() {
    if (!at || busy) return;
    busy = true;
    try {
      const r = await app.engine.call('project.add', { path: at.path, machineId });
      app.say(W.projectAdded(r.project.name));
      onAdded?.(r.project.id);
      onDone();
    } catch (e) {
      app.fail(e);
    }
    busy = false;
  }
  const base = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;
  /** Enter in the field opens the path typed, never the dialog's Add. */
  function typedKey(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.isComposing) return;
    e.preventDefault();
    if (typed.trim()) void go(typed.trim());
  }
</script>

<Ask title={WSETD.addThereTitle(name)} yes={at ? WSETD.addThis(base(at.path)) : W.add} wide {busy} disabled={!at} why={WSETD.addThereWait} onYes={add} {onDone}>
  <div class="there pjfp" data-there={machineId}>
    {#if at}
      <div class="tp"><span class="cm mono ell" data-tip={at.path}>{at.path}</span>{#if at.parent}<button type="button" class="lk k" onclick={() => go(at?.parent, true)}><Icon name="arrow-up" size={13} />{WSETD.up}</button>{/if}</div>
      <div class="tf">
        <input class="field mono" type="text" aria-label={WR26P.pathLabel} placeholder={WR26P.pathHint} autocomplete="off" autocapitalize="off" spellcheck="false" bind:value={typed} oninput={() => (error = null)} onkeydown={typedKey} />
        <button type="button" class="btn out k" aria-disabled={!typed.trim()} onclick={() => typed.trim() && go(typed.trim())}>{WR26P.pathGo}</button>
      </div>
      {#if error}<p class="dim err" role="alert">{error}</p>{/if}
      <div class="tl" bind:this={list}>
        {#each at.folders as f (f.path)}
          <button type="button" class="ti k" class:on={f.path === from} aria-current={f.path === from ? 'true' : undefined} onclick={() => go(f.path)}><Icon name={f.git ? 'git-branch' : 'folder'} size={14} /><span class="ell bidi">{f.name}</span></button>
        {:else}
          <span class="dim">{WSETD.noFolders}</span>
        {/each}
        {#if at.more}<span class="dim">{WSETD.moreFolders}</span>{/if}
      </div>
    {:else if error}
      <p class="dim" role="alert">{error}</p>
    {:else}
      <p class="dim">{WSETD.loadingFolders(name)}</p>
    {/if}
  </div>
</Ask>

<style>
  .there {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 4px 0 14px;
  }
  .tp {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 12px;
    color: var(--color-m1);
  }
  .tp .cm {
    flex: 1;
    min-width: 0;
  }
  .tf {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .tf .field {
    flex: 1;
    min-width: 0;
    font-size: 12.5px;
  }
  .tf .btn {
    flex: none;
  }
  .dim.err {
    margin: -2px 0 0;
    padding: 0 2px;
    color: var(--color-red);
    overflow-wrap: anywhere;
  }
  .tl {
    display: flex;
    flex-direction: column;
    gap: 1px;
    max-height: 280px;
    overflow: auto;
    overscroll-behavior: contain;
    padding: 4px;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-10);
    background: var(--color-pop);
  }
  .ti {
    display: flex;
    flex: none;
    gap: 9px;
    align-items: center;
    min-height: 32px;
    padding: 0 9px;
    border-radius: var(--radius-8);
    text-align: left;
    font-size: 13px;
    background: transparent;
    color: var(--color-tx);
    outline: none;
  }
  .ti :global(.ic) {
    flex: none;
    color: var(--color-m1);
  }
  .ti.on {
    background: var(--color-sel);
    font-weight: 600;
  }
  .ti:focus-visible {
    background: var(--color-hov);
    box-shadow: inset 0 0 0 2px var(--color-blue);
  }
  .ti:active {
    background: var(--color-sel);
  }
  @media (hover: hover) and (pointer: fine) {
    .ti:not(.on):hover {
      background: var(--color-hov);
    }
  }
  .dim {
    color: var(--color-m2);
    font-size: 12.5px;
    padding: 6px 9px;
  }
</style>
