<script lang="ts">
  // A picture a reply points to (THREAD-01): read from the thread's computer through the engine under
  // the thread's file rules, an SVG made anew first (svg.ts). It opens large in the viewer with the reply's other pictures;
  // a right-click or a long press offers what the viewer's keys do. A picture on the web is never fetched: its place
  // says so, with its link to open in the browser by hand. Read only once it is near the screen.
  import { imageSource } from '../screens/thread/reply-media';
  import { onDestroy } from 'svelte';
  import { useApp } from '../state/context';
  import { openLink } from '../state/work.svelte';
  import Icon from '../ui/Icon.svelte';
  import { isWeb, nameOf, show, Unshown, type Shown } from './files';
  import { openViewer, type Source } from './view.svelte';
  import { offer, type PicAct } from './registry';
  import { attachTo, can, copyPicture, openInApp, saveBlob, sharePicture } from './actions';
  import { WM } from './words-media';
  import { scrollerOf } from './near';
  import { allowThread, setAlways, webAllowed } from './web-pictures.svelte';

  // Round 15, lane visuals (part 6): `tile` is a picture in a gallery's tile (it fills it, cropped); a picture on the
  // web loads once the person allows it for the thread, or always (web-pictures.svelte.ts), straight from the web
  // with no referrer, never through the engine; only https.
  let { src, given, alt = '', thread, inline = false, siblings, tile = false, open: opened }: { src: string; given?: Shown; alt?: string; thread?: string; inline?: boolean; siblings?: { src: string; alt: string }[]; tile?: boolean; open?: () => void } = $props();
  const app = useApp();
  let shown = $state.raw<Shown | null>(null);
  let why = $state<string | null>(null);
  const name = $derived(shown?.name || nameOf(src));
  const web = $derived(isWeb(src));
  const reference = $derived(imageSource(src, alt));
  const https = $derived(/^https:\/\//i.test(src.trim()));
  const webOk = $derived(web && https && webAllowed(thread));
  let webGone = $state(false);
  const host = $derived.by(() => {
    try {
      return new URL(src).host;
    } catch {
      return src;
    }
  });

  function near(node: HTMLElement) {
    if (given) return;
    const io = new IntersectionObserver((es) => {
      if (!es.some((x) => x.isIntersecting)) return;
      io.disconnect();
      load();
    }, { root: scrollerOf(node), rootMargin: '400px' });
    io.observe(node);
    return { destroy: () => io.disconnect() };
  }
  // The same block can be reused as streamed Markdown settles or its thread changes.
  // Never paint an old response into a different reply.
  let request = 0;
  let retryAfterTurn = $state(false);
  $effect(() => {
    void thread;
    void src;
    request++;
    shown = given ?? null;
    why = null;
    webGone = false;
    retryAfterTurn = false;
  });
  $effect(() => {
    if (!retryAfterTurn || !thread) return;
    const run = app.shells.get(thread)?.run;
    if (run && run !== 'working' && run !== 'waiting') retry();
  });
  function retry() {
    retryAfterTurn = false;
    why = null;
  }
  function load() {
    const attempt = ++request;
    const run = thread && app.shells.get(thread)?.run;
    const live = run === 'working' || run === 'waiting';
    retryAfterTurn = false;
    why = null;
    show(app, thread, src).then(
      (s) => { if (attempt === request) shown = s; },
      (e) => {
        if (attempt !== request) return;
        why = e instanceof Unshown ? e.why : 'failed';
        retryAfterTurn = live && (why === 'outside' || why === 'missing');
      },
    );
  }
  const source = (x: { src: string; alt: string }): Source => ({ key: `${thread}\n${x.src}`, name: nameOf(x.src), thread, load: () => show(app, thread, x.src) });
  function open() {
    if (opened) return opened();
    const list = (siblings ?? [{ src, alt }]).filter((x) => !isWeb(x.src));
    const k = Math.max(0, list.findIndex((x) => x.src === src));
    openViewer(app, list.map(source), k);
  }
  const [key, drop] = offer(() => {
    const s = shown;
    if (!s) return null;
    const c = can(app, s, thread);
    const items: PicAct[] = [{ label: WM.openPicture(name), icon: 'eye', run: open }];
    if (c.copy) items.push({ label: WM.copyPicture, icon: 'copy', run: () => copyPicture(app, s) });
    if (c.save) items.push({ label: WM.savePicture, icon: 'arrow-down', run: () => saveBlob(app, s.name || name, s.blob) });
    if (c.open) items.push({ label: WM.open, icon: 'external-link', run: () => openInApp(app, s) });
    if (c.share) items.push({ label: WM.share, icon: 'send', run: () => sharePicture(s) });
    if (c.attach && thread) items.push({ label: WM.attach, icon: 'paperclip', run: () => attachTo(app, thread, s.blob, s.name || name) });
    if (c.markup) items.push({ label: WM.markUp, icon: 'pencil', run: () => openViewer(app, [source({ src, alt })], 0, true) });
    return { title: name, items };
  });
  onDestroy(() => {
    request++;
    drop();
  });
</script>

{#if webOk && !webGone}
  <button class="rpic k" data-reply-image={reference} class:inl={inline} class:tile aria-label={WM.openLink + ': ' + (alt || host)} data-tip={host} onclick={() => openLink(src)}>
    <img src={src.trim()} alt={alt || host} draggable="false" referrerpolicy="no-referrer" onerror={() => (webGone = true)} />
  </button>
{:else if web && https && !webGone}
  <span class="rpic-off rpic-web" data-reply-image={reference} class:inl={inline} class:tile role="note">
    <Icon name="globe" size={14} /><span class="rp-w">{WM.webAsk}</span>
    <button class="lk" onclick={() => allowThread(thread)}>{WM.webLoad}</button>
    <button class="lk" onclick={() => setAlways(true)}>{WM.webAlways}</button>
    {#if !inline}<span class="rp-p">{host}</span>{/if}
  </span>
{:else if shown && shown.mime.startsWith('model/')}
  {#await import('../markdown/Model.svelte') then M}<M.default path={src} {thread} given={shown} />{/await}
{:else if shown && shown.mime === 'text/html'}
  {#await import('../markdown/HtmlCard.svelte') then H}<H.default path={src} {thread} given={shown} />{/await}
{:else if shown}
  <button class="rpic k" data-reply-image={reference} class:inl={inline} class:tile data-pic={key} aria-label={WM.openPicture(alt || name)} data-tip={name} onclick={open}>
    <img src={shown.url} alt={alt || name} draggable="false" />
  </button>
{:else if why}
  <span class="rpic-off" data-reply-image={reference} class:inl={inline} class:tile role="note">
    <Icon name={why === 'web' ? 'globe' : 'circle-alert'} size={14} /><span class="rp-w">{WM.why[why] ?? WM.why.failed}</span>
    {#if web}<button class="lk" onclick={() => openLink(src)}>{WM.openLink}</button>
    {:else if why === 'failed' || why === 'missing' || why === 'outside'}<button class="lk" onclick={retry}>{WM.tryAgain}</button>{/if}
    {#if !inline}<span class="rp-p">{web ? host : name}</span>{/if}
  </span>
{:else}
  {#key [thread, src]}
    <span class="rpic-wait" data-reply-image={reference} class:inl={inline} class:tile use:near role="img" aria-label={WM.loading}><span>{alt || name}</span></span>
  {/key}
{/if}
