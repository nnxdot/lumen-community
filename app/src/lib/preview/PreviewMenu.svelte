<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import { tick } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { openPreview } from './open.svelte';
  import { newPage, pageName, stamp, thumbnails, type PagePrefs } from './recent.svelte';

  let { id, urls, prefs, full = $bindable(false) }: {
    id: string; urls: string[]; prefs: PagePrefs; full?: boolean;
  } = $props();
  const app = useApp();
  const current = $derived(app.shells.get(id)?.preview);
  const pictures = thumbnails(app);
  const ordered = $derived.by(() => {
    const rank = new Map(prefs.value.pins.map((key, index) => [key, index]));
    const pinned = new Map(urls.map(url => [url, rank.get(stamp(url)) ?? rank.size]));
    return urls.slice().sort((a, b) => pinned.get(a)! - pinned.get(b)!);
  });
  const label = (url: string) => url.replace(/^https?:\/\//, '').split(/[?#]/)[0].replace(/\/$/, '');
  const states = $derived(Date.now() - prefs.health.at < 30000 ? prefs.health.byPage : {});
  const pinned = (url:string) => prefs.value.pins.includes(stamp(url));
  let expanded = $state(false);
  let checking = $state(false);
  const online = $derived(ordered.filter(u => states[u] === 'ok' && !pinned(u)));
  const offline = $derived(ordered.filter(u => down(u) && !pinned(u)));
  const visible = $derived([...ordered.filter(pinned), ...online, ...ordered.filter(u => !pinned(u) && !down(u) && states[u] !== 'ok')]);
  const group = $derived(offline.length > 1);
  const short = (url:string) => /^(?:https?:\/\/)[^/]+\/?(?:[?#]|$)/.test(url) ? label(url) : pageName(url);
  const down = (u: string) => states[u] === 'down';
  const live = $derived(ordered.filter(u => states[u] === 'ok').length);
  let head = $state<HTMLElement | null>(null);

  // Sample each server once, only while the full list is open. Never start a
  // forward or change the thread's selected page for a status check.
  $effect(() => {
    const store = prefs;
    if (!full) {
      expanded = false;
      return;
    }
    const threadId = id;
    checking = true;
    const answers:Record<string,string> = {};
    const hosts = new Map<string, string[]>();
    for (const url of urls) {
      const host = /^http:\/\/[^/]+/.exec(url)?.[0];
      if (!host) continue;
      if (!hosts.has(host)) hosts.set(host, []);
      hosts.get(host)!.push(url);
    }
    const todo = [...hosts.values()];
    let gone = false;
    async function read() {
      while (todo.length && !gone) {
        const group = todo.shift()!;
        const url = group[0];
        const answer = await app.engine.call('preview.check', { threadId, url }).catch(() => null);
        if (gone || answer?.url !== url) continue;
        for (const u of group) answers[u] = answer.state;
      }
    }
    // Commit once. Never shuffle rows under a mouse or keyboard selection while checks stream in.
    void Promise.all([read(),read()]).then(() => {
      if (gone) return;
      store.health = {at:Date.now(),byPage:answers};
      checking = false;
    });
    return () => { gone = true; };
  });

  function show(e: Event) {
    e.preventDefault();
    // This popover opens above +. Keep its top edge fixed while replacing
    // the quick actions, and reset scroll before returning to those actions.
    const menu = head?.closest<HTMLElement>('.pv-menu');
    if (menu) {
      if (!full) menu.style.setProperty('--preview-height', menu.offsetHeight + 'px');
      menu.scrollTop = 0;
    }
    full = !full;
    void tick().then(() => head?.focus({ preventScroll: true }));
  }
  function pin(e: Event, url: string) {
    e.preventDefault();
    const key = stamp(url);
    const known = new Set(urls.map(stamp));
    const pins = prefs.value.pins.filter(x => known.has(x));
    prefs.save(newPage(current), pins.includes(key) ? pins.filter(x => x !== key) : [key, ...pins]);
  }
  async function pick(url: string) {
    const threadId = id;
    const seen = newPage(current);
    const devicePrefs = prefs;
    try {
      if (current?.url !== url) await app.engine.call('preview.set', { threadId, url });
      if (app.detail?.id !== threadId && app.sel !== threadId) return;
      devicePrefs.save(seen);
      openPreview(app, threadId);
    } catch (e) { app.warn(e instanceof Error ? e.message : String(e)); }
  }
</script>

{#snippet mark(url:string)}
  {@const pic = pictures.get(id + ':' + url)}
  <span class="tile" class:up={states[url]==='ok'}>
    {#if pic}<img src={pic} alt=""/>
    {:else}<Icon name={pinned(url) ? 'pin' : 'terminal'} size={15}/>{/if}
  </span>
{/snippet}

{#snippet row(url:string)}
  <div class="pv-row" class:offline={down(url)}>
    <DropdownMenu.Item class="pi pv-pick" onSelect={() => void pick(url)} aria-label={'Preview ' + label(url) + (down(url) ? ', offline' : '')}>
      {@render mark(url)}
      <span class="info"><b class="ell">{short(url)}</b>{#if short(url)!==label(url)}<small class="ell">{label(url)}</small>{/if}</span>
      {#if down(url)}<span class="status">Offline</span>
      {:else if states[url]==='ok'}<span class="status up">Live</span>{/if}
    </DropdownMenu.Item>
    <DropdownMenu.Item class="pi pv-pin" aria-label={(pinned(url) ? 'Unpin ' : 'Pin ') + label(url)} onSelect={e => pin(e, url)}>
      <span class:pinned={pinned(url)}><Icon name="pin" size={15} /></span>
    </DropdownMenu.Item>
  </div>
{/snippet}

<DropdownMenu.Item bind:ref={head} class="pv-heading" onSelect={show}>
  {#if full}<Icon name="chevron-left" size={14} />All previews
    {#if checking}<span class="all">Checking…</span>{:else if live}<span class="live">{live} live</span>{/if}
  {:else}
    <Icon name="globe" size={15}/>Previews <span class="all">View all {urls.length}<Icon name="chevron-right" size={13} /></span>
  {/if}
</DropdownMenu.Item>
{#if full}
  {#if !visible.length && group}
    <div class="rest">
      <svg width="106" height="61" viewBox="0 0 106 61" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <ellipse cx="53" cy="33" rx="46" ry="25" fill="var(--color-acc-pale)" stroke="none"/>
        <path d="M12 49h80M24 41h54M86 17v8m-4-4h8M15 28h6m-3-3v6"/>
        <rect x="27" y="13" width="49" height="36" rx="6" fill="var(--color-pop)"/>
        <path d="M28 22h47M33 18h1m4 0h1M42 33q3 4 6 0m8 0q3 4 6 0M50 40h3"/>
        <path d="M74 3a12 12 0 1 0 11 15Q71 19 74 3Z" fill="var(--color-amberline)" stroke="var(--color-amber)"/>
      </svg>
      <b>No previews running</b>
      <span>Start a server to see it here.</span>
    </div>
  {/if}
  {#each visible as url (url)}{@render row(url)}{/each}
  {#if group}
    <DropdownMenu.Item class="pi pv-fold" aria-expanded={expanded} onSelect={e=>{e.preventDefault();expanded=!expanded}}>
      <Icon name="clock" size={15}/> Offline history <span class="sp"></span>{offline.length}<Icon name={expanded?'chevron-up':'chevron-down'} size={14}/>
    </DropdownMenu.Item>
  {/if}
  {#if !group || expanded}
    {#each offline as url (url)}{@render row(url)}{/each}
  {/if}
{:else}
  <div class="pv-quick">
    {#each visible.slice(0,3) as url (url)}
      <DropdownMenu.Item class="pv-short" onSelect={() => void pick(url)} aria-label={'Preview ' + label(url)} data-tip={label(url)}>
        {@render mark(url)}<span class="ell">{short(url)}</span>
        {#if states[url]==='ok'}<span class="signal" aria-label="Live"></span>{:else if down(url)}<span class="status">Offline</span>{/if}
      </DropdownMenu.Item>
    {:else}
      <span class="quiet">No previews running</span>
    {/each}
  </div>
  <DropdownMenu.Separator class="sepr" />
{/if}

<style>
  :global(.pop.pv-menu) {
    width: min(334px, calc(100vw - 20px));
    max-height: min(80dvh,var(--bits-dropdown-menu-content-available-height,80dvh));
    overflow-y:auto;
    scrollbar-gutter:stable;
  }
  :global(.pop.pv-menu.pv-history) {
    height:var(--preview-height, 340px);
    max-height:min(var(--preview-height, 365px),var(--bits-dropdown-menu-content-available-height,75dvh));
  }
  :global(.pop .pv-heading) { display:flex; align-items:center; gap:7px; cursor:pointer; min-height:36px; padding:6px 9px; font-size:13px; font-weight:600; color:var(--color-tx); border-radius:var(--radius-8); }
  :global(.pop.pv-history .pv-heading) { position:sticky; top:0; background:var(--color-pop); z-index:1; }
  .all,.live { margin-left:auto; display:flex; align-items:center; gap:4px; color:var(--color-acc-tx); font-size:12px; }
  .live,.status.up { color:var(--color-green); }
  .pv-quick { display:grid; gap:2px; padding-bottom:4px; grid-template-columns:minmax(0,1fr); }
  .pv-quick :global(.pv-short) { display:flex; align-items:center; gap:9px; padding:4px 9px; min-width:0; font-size:13px; cursor:pointer; border-radius:var(--radius-8); }
  :global(.pop .pv-short[data-highlighted]),:global(.pop .pv-heading[data-highlighted]) { background:var(--color-hov); }
  .tile { display:grid; place-items:center; flex:none; border-radius:var(--radius-8); overflow:hidden; width:26px; height:24px; color:var(--color-acc-tx); background:var(--color-acc-pale); }
  .tile img { width:100%; height:100%; object-fit:cover; }
  .pv-row { scroll-margin-block-start:46px; display:grid; align-items:center; grid-template-columns:minmax(0,1fr) 38px; }
  .pv-row :global(.pi.pv-pick) { min-width:0; min-height:42px; height:auto; gap:9px; padding:6px 9px; }
  .status { margin-inline-start:auto; flex:none; color:var(--color-m2); font-size:11.5px; }
  .signal { margin-inline-start:auto; flex:none; border-radius:50%; background:var(--color-dot-on); width:7px; height:7px; }
  .offline .tile { background:var(--color-s1); color:var(--color-m2); }
  .info { display:grid; gap:2px; min-width:0; }
  .info b { font-size:13px; font-weight:550; }
  .info small,.quiet,.rest span { font-size:12px; color:var(--color-m1); }
  .quiet { padding:6px 10px; }
  .pv-row :global(.pi.pv-pin) { justify-content:center; padding:0; color:var(--color-m2); }
  .pv-row .pinned :global(.ic) { color:var(--color-acc-tx); }
  .rest { text-align:center; padding:12px 6px 18px; display:grid; justify-items:center; gap:4px; }
  .rest svg { color:var(--color-acc-tx); margin-bottom:6px; }
  :global(.pop .pi.pv-fold) { color:var(--color-m1); min-height:38px; background:var(--color-s1); }
  :global(.pop .pi.pv-fold[data-highlighted]) { background:var(--color-hov); }
  @media(pointer:coarse) {
    :global(.pop :is(.pv-heading,.pv-short,.pi.pv-fold,.pi.pv-pick,.pi.pv-pin)) { min-height:44px }
    .pv-row { grid-template-columns:minmax(0,1fr) 44px }
  }
</style>
