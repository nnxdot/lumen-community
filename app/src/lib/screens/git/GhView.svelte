<script lang="ts">
  // Round 16, lane ghlinks: a GitHub link opened in Lumen. `pane`: beside a thread on a computer (the thread list keeps
  // its width; Preview, Files and a side chat give way, one pane at a time), resized at its left edge. `page`: a page of
  // its own on a phone and over the Fold's right page, Back to return. `win`: a window of its own. Its head names the
  // repository and the item, with Open in browser and Copy link always; Back through the links followed inside it;
  // Open in Repository for one of this computer's projects; Open in a new window and Close beside a thread.
  import { onDestroy, untrack } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { openLink } from '../../state/link';
  import { dragRegion } from '../../shell/window.svelte';
  import { listLayout, listSide, listW } from '../list-side.svelte';
  import { closeGhPage, closeGhPane, gho } from './gh-links.svelte';
  import { ghLabel, type GhAt } from './gh-ref';
  import { WGL } from './words-ghlinks';
  import { warmPage } from './gh-cache';
  import GhBody from './GhBody.svelte';
  import GhAvatar from './GhAvatar.svelte';
  import { WGK } from './words-ghlook';
  import './ghlook.css';
  import './git.css';
  import './ghview.css';

  let { mode, owner }: { mode: 'pane' | 'page' | 'win'; owner?: string } = $props();
  const app = useApp();
  const stack = $derived(mode === 'pane' ? (gho.pane[owner!] ?? []) : mode === 'page' ? (gho.page ?? []) : (gho.win ?? []));
  const at = $derived(stack.at(-1) as GhAt | undefined);
  const touch = $derived(mode === 'page');
  // The thread it opened from (beside it, or the open thread under a phone's page).
  const tid = $derived(owner ?? app.sel ?? undefined);
  let pid = $state<string | null>(null);
  // The head's name: the repository (cut first where it is long), then what in it, kept whole.
  const suffix = $derived(!at ? '' : at.n ? `#${at.n}` : at.sha ? `@${at.sha.slice(0, 7)}` : at.path ? `· ${at.path.split('/').pop()}` : '');
  // Round 17: the repository's three places, a switch under the head: its own page, its pull requests, its issues.
  const tabOf = (k: GhAt['k']) => (k === 'pr' || k === 'prs' ? 'prs' : k === 'issue' || k === 'issues' ? 'issues' : 'code');
  let seen = $state<GhAt['k'] | null>(null);
  const tab = $derived(at ? tabOf(seen ?? at.k) : 'code');
  // A deliberate hover gets a head start without reading every tab on every visit.
  let hover: ReturnType<typeof setTimeout> | undefined;
  const cancelHover = () => clearTimeout(hover);
  onDestroy(cancelHover);
  function prepare(t: string, delay = 0) {
    cancelHover();
    const target = at;
    if (!target || t === tab) return;
    const warm = () => {
      if (target === at) warmPage(app, { repo: target.repo, k: t === 'prs' || t === 'issues' ? t : 'repo' });
    };
    if (delay) hover = setTimeout(warm, delay);
    else warm();
  }
  function toTab(t: 'code' | 'prs' | 'issues') {
    cancelHover();
    seen = null;
    if (!at || (t === tab && (at.k === 'repo' || at.k === 'prs' || at.k === 'issues'))) return;
    const base = `https://github.com/${at.repo}`;
    const next: GhAt = t === 'code' ? { repo: at.repo, k: 'repo', href: base } : { repo: at.repo, k: t, href: `${base}/${t === 'prs' ? 'pulls' : 'issues'}` };
    if (mode === 'pane') gho.pane[owner!] = [...stack, next];
    else if (mode === 'page') gho.page = [...stack, next];
    else gho.win = [...stack, next];
  }

  function back() {
    if (mode === 'page') return void closeGhPage();
    if (stack.length < 2) return;
    if (mode === 'pane') gho.pane[owner!] = stack.slice(0, -1);
    else gho.win = stack.slice(0, -1);
  }
  function copy() {
    if (!at) return;
    app.copy(at.href);
    app.say(WGL.copied);
  }
  // What is open is read once: closing the pane empties `at`.
  async function inRepository() {
    const now = at;
    if (!now || !pid) return;
    const { openAway } = await import('./gh-open');
    if (mode === 'pane') closeGhPane(owner!);
    if (mode === 'page') gho.page = null;
    void openAway(app, now);
  }
  async function newWindow() {
    const now = at;
    if (!now) return;
    const [{ openOwnWindow }, { ghWindowId, ghTitle }] = await Promise.all([import('../side/side.svelte'), import('./gh-open')]);
    await openOwnWindow(app, 'gh', ghWindowId(now.href), ghTitle(now));
    closeGhPane(owner!);
  }
  const canWindow = $derived(mode === 'pane' && app.layout === 'computer' && !app.client);

  // The pane's width: the person's once dragged (this session), else a share of what the list leaves, as Files'.
  const LEAST = 320;
  let box: HTMLElement | undefined = $state();
  let mine = $state(0);
  const lay = $derived(listLayout(app));
  const beside = $derived(!listSide.hidden && !listSide.narrow);
  const room = $derived(listW.win - (beside ? lay.w : 0));
  const clamp = (v: number) => Math.min(Math.max(LEAST, Math.round(room * 0.7)), Math.max(LEAST, v));
  const w = $derived(clamp(mine || room * (beside ? 0.5 : 0.56)));
  $effect(() => {
    if (mode !== 'pane') return;
    const det = box?.parentElement;
    if (!det) return;
    det.style.setProperty('--ghw', `${w}px`);
    return () => det.style.removeProperty('--ghw');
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
    drag = null;
    dragging = false;
  }
  function gripKey(e: KeyboardEvent) {
    const d = e.key === 'ArrowLeft' ? 20 : e.key === 'ArrowRight' ? -20 : 0;
    if (!d) return;
    e.preventDefault();
    mine = clamp(w + d);
  }
  // Esc in the pane (not in its fields): back through its links, then closed.
  function keydown(e: KeyboardEvent) {
    const t = e.target as HTMLElement | null;
    if (e.key !== 'Escape' || mode !== 'pane' || !box?.contains(t) || t?.matches('textarea, input') || t?.closest('[role=menu], [role=dialog], [role=alertdialog]')) return;
    e.preventDefault();
    e.stopPropagation();
    if (stack.length > 1) back();
    else untrack(() => closeGhPane(owner!));
  }
</script>

<svelte:window onkeydowncapture={keydown} />

{#snippet tabsRow()}
    <nav class="ghtabs" class:touch aria-label={WGK.tabs}>
      {#each [['code', WGK.code, 'book-open'], ['prs', WGK.prs, 'git-pull-request'], ['issues', WGK.issues, 'circle-dot']] as [t, words, ic] (t)}
        <button class="ghtab k" aria-current={tab === t ? "page" : undefined}
          onpointerenter={(e) => { if (e.pointerType === 'mouse') prepare(t, 120); }} onpointerleave={cancelHover}
          onpointerdown={() => prepare(t)} onclick={() => toTab(t as 'code' | 'prs' | 'issues')}><Icon name={ic} size={14} /><span>{words}</span></button>
      {/each}
    </nav>
{/snippet}

{#if at}
  <section class="ghv {mode}" class:dragging bind:this={box} data-ghpane={mode === 'pane' ? owner : mode} aria-label={`${WGL.github} · ${ghLabel(at)}`}>
    {#if mode === 'pane'}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div class="ghgrip" role="separator" aria-orientation="vertical" aria-label={WGL.resize} aria-valuenow={w} aria-valuemin={LEAST} tabindex="0" data-tip={WGL.resize} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onkeydown={gripKey}><span class="ghknob"></span></div>
    {/if}
    {#if touch}
      <div class="pnav ghnav">
        <div class="rowx">
          <button class="rb k" aria-label={WGL.back} onclick={back}><Icon name="chevron-left" size={19} /></button>
          <span class="ttl"><h1 class="ghname" data-label={ghLabel(at)}><span class="ell bidi">{at.repo}</span>{#if suffix}<span class="ghsuf">{suffix}</span>{/if}</h1><small class="ell">{WGL.github}</small></span>
          <button class="rb k" aria-label={WGL.copyLink} onclick={copy}><Icon name="link" size={19} /></button>
          <button class="rb k" aria-label={WGL.openInBrowser} onclick={() => openLink(at!.href)}><Icon name="external-link" size={19} /></button>
        </div>
      </div>
    {:else}
      <div class="ghbar" data-tauri-drag-region={dragRegion}>
        {#if stack.length > 1}<button class="ib k" aria-label={WGL.back} data-tip={WGL.back} onclick={back}><Icon name="arrow-left" /></button>{:else}<GhAvatar login={at.repo.split('/')[0]} size={18} square />{/if}
        <b class="ghtitle ghname" data-label={ghLabel(at)}><span class="ell bidi">{at.repo}</span>{#if suffix}<span class="ghsuf">{suffix}</span>{/if}</b>
        <span class="sp"></span>
        {#if pid}<button class="ib k" aria-label={WGL.inRepository} data-tip={WGL.inRepository} onclick={inRepository}><Icon name="git-branch" /></button>{/if}
        <button class="ib k" aria-label={WGL.copyLink} data-tip={WGL.copyLink} onclick={copy}><Icon name="link" /></button>
        {#if canWindow}<button class="ib k" aria-label={WGL.newWindow} data-tip={WGL.newWindow} onclick={newWindow}><Icon name="app-window" /></button>{/if}
        <!-- Named in words where the pane has the room; else its icon, named for a screen reader and its tooltip. -->
        {#if mode === 'pane' && w < 480}<button class="ib k" aria-label={WGL.openInBrowser} data-tip={WGL.openInBrowser} onclick={() => openLink(at!.href)}><Icon name="external-link" /></button>{:else}<button class="btn out k ghopen" aria-label={WGL.openInBrowser} data-tip={WGL.openInBrowser} onclick={() => openLink(at!.href)}><Icon name="external-link" size={14} /><span>{WGL.openInBrowser}</span></button>{/if}
        {#if mode === 'pane'}<button class="ib k" aria-label={WGL.close} data-tip={WGL.close} onclick={() => closeGhPane(owner!)}><Icon name="arrow-right-to-line" /></button>{/if}
      </div>
    {/if}
    {#if !touch}{@render tabsRow()}{/if}
    <div class="ghscroll" class:pdet={touch} data-cx="gh:">
      {#if touch}{@render tabsRow()}{/if}
      {#key at.href}<GhBody {at} threadId={tid} {touch} onProject={(p) => (pid = p)} onKind={(k) => (seen = k)} />{/key}
    </div>
  </section>
{/if}
