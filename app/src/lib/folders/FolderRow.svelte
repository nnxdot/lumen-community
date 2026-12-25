<script lang="ts">
  // Round 28 (lane folders, Sam's 105; her picks her/105-folder-comfortable.png and her/105-folder-compact.png): a
  // folder's row in the Inbox and Threads, on a computer, a phone and the Fold. Comfortable: the folder's tile (its
  // icon, her picture, or the theme's) where a thread's picture would be, its name in bold, and under it what is going
  // on inside (1 asks to run · 1 working); its count and chevron at the right; the blue dot when something inside is
  // unread. Compact: a variation of a group's head line, a small folder, its name, its count and the chevron. A press
  // (or Enter) opens and closes it, kept on this device; its menu (right click, the Menu key, a long press) renames
  // it, changes its icon or deletes it. A thread dragged onto it goes in (inbox/drag.ts lights it).
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { n0 } from '../words';
  import { listDensity } from '../inbox/density.svelte';
  import { WFD } from '../words-r28-folders';
  import { foldersOf, fx, lookOf, setOpen } from './store.svelte';
  import { summary, type FolderItem, type Part } from './model';
  import './folders.css';

  let { x, phone = false }: { x: FolderItem; phone?: boolean } = $props();
  const app = useApp();
  const f = $derived(foldersOf(app).find((y) => y.id === x.fid));
  const look = $derived(f ? lookOf(f, x.open) : { icon: 'folder' });
  const cpt = $derived(listDensity.v === 'compact');
  const kids = $derived(f ? f.threads.map((id) => app.shells.get(id)).filter((s) => !!s) : []);
  const unread = $derived(kids.some((s) => s.unread && !s.done));
  type St = Parameters<typeof summary>[0][number];
  const stateOf = (s: (typeof kids)[number]): St => {
    if (s.done) return 'done';
    const k = s.attention.kind;
    if (k === 'request') return 'run';
    if (k === 'question') return 'ask';
    if (k === 'failure') return 'failed';
    if (k === 'review') return 'review';
    if (s.run === 'working' || k === 'working') return 'working';
    if (k === 'finished') return 'replied';
    return 'idle';
  };
  // What its line says, the most pressing first (an archived thread is in Archived, not counted here).
  const parts = $derived(summary(kids.filter((s) => !s.archived).map(stateOf)));
  const TONE: Partial<Record<Part['k'], string>> = { run: 'am', ask: 'am', need: 'am', failed: 'rd' };
  const word = (p: Part) => WFD.part[p.k](p.n);
  const toggle = () => setOpen(x.fid, !x.open);
</script>

{#if f}
  <div class="irw r28fw" data-fd={x.fid}>
    {#if cpt}
      <button class="gh fold k r27g r28fc" class:shut={!x.open} class:r28ph={phone} data-cx="fd:{x.fid}" aria-expanded={x.open} aria-label="{x.open ? WFD.close(f.name) : WFD.open(f.name)}, {WFD.threads(x.n)}" onclick={toggle}>
        {#if unread}<span class="u" aria-label={WFD.unread}></span>{/if}
        {#if look.picture}<img class="r28fp" src={look.picture} alt="" draggable="false" />{:else}<Icon name={look.icon} size={phone ? 16 : 15} class="r28ci" />{/if}
        <span class="ell bidi">{f.name}</span><span class="gn">{n0(x.n)}</span>
        <span class="r27sp"></span><Icon name="chevron-down" size={phone ? 15 : 14} class="fch" />
      </button>
    {:else}
      <button class="ir fdr k" class:got={fx.got === x.fid} class:un={unread} class:shut={!x.open} class:r28ph={phone} data-cx="fd:{x.fid}" aria-expanded={x.open} aria-label="{x.open ? WFD.close(f.name) : WFD.open(f.name)}, {WFD.threads(x.n)}" onclick={toggle}>
        {#if unread}<span class="u" aria-label={WFD.unread}></span>{/if}
        <span class="fdi" aria-hidden="true">{#if look.picture}<img src={look.picture} alt="" draggable="false" />{:else}<Icon name={look.icon} size={phone ? 21 : 19} />{/if}</span>
        <span class="fdt ell bidi">{f.name}</span>
        <span class="fdn">{n0(x.n)}<Icon name="chevron-down" size={13} class="fch" /></span>
        <span class="fds ell">{#each parts as p, i (p.k)}{#if i}<span class="fdd">·</span>{/if}<span class="fdp {TONE[p.k] ?? ''}">{word(p)}</span>{/each}</span>
      </button>
    {/if}
  </div>
{/if}
