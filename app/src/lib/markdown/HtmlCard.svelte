<script lang="ts">
  // An HTML card in a reply (THREAD-17): a page the agent wrote. Round 15, lane visuals (part 8; Sam: "yea" to its
  // scripts running), as drawn (pass3/5-html): in the visual card, the page runs its own scripts on an origin of the
  // shell's own (card.rs: lumen-card://, its page card-host.html under card-csp.txt), in a frame sandboxed with
  // scripts alone: it can't reach the network, the app, its storage or its API, the engine or a file, and a link or
  // a form in it goes nowhere. It is sent the page once, and it tells back only its height, which the card takes up
  // to its own limit; Show more makes room; Run it again starts it afresh; Expand gives it the window. Where the shell
  // has no such origin (an older app, a plain browser), the card is drawn as before: still, its scripts off.
  // Round 15 (join; Sam: "by themselves"): it runs as soon as it shows, on every platform, with no press first. A page
  // that loops forever may hold up the whole app where the webview keeps the card's frame in the app's own process
  // (WKWebView, WebKitGTK and Android's WebView may); Sam was told and chose this. It stays running while the reply is
  // on screen.
  // Round 23 (lane cardcpu; Sam: a starfield card kept Lumen busy while she only looked at it): the card's page runs
  // behind Lumen's prelude (card-host.html), and the window's one pacer (card-pace.ts) holds it while it isn't seen and
  // shares a budget between the cards that are. A page over its share is slowed and says so here, quietly, with Full
  // speed, which lifts it for this card until she leaves the thread.
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import { knownShell } from '../shell/index';
  import Icon from '../ui/Icon.svelte';
  import VisualCard from './VisualCard.svelte';
  import { WM } from '../media/words-media';
  import type { Shown } from '../media/files';
  import { pacer, type Hand } from './card-pace';

  let { html, path, height, thread, given, title }: { html?: string; path?: string; height?: number; thread?: string; given?: Shown; title?: string } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const STILL = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; form-action 'none'; base-uri 'none'";
  const origin = knownShell?.cardOrigin?.() ?? null;
  let page = $state<string | null>(null);
  let why = $state<string | null>(null);
  let tall = $state(false);
  let full = $state(false);
  let run = $state(0);
  let told = $state(0);
  let frame: HTMLIFrameElement | undefined = $state();
  let hand = $state<Hand | null>(null);
  let slowed = $state(false);
  let lifted = $state(false);
  $effect(() => {
    const f = frame;
    if (!f) return;
    const h = pacer().add(f, (m) => f.contentWindow?.postMessage(m, '*'), untrack(() => lifted));
    hand = h;
    return () => {
      h.drop();
      if (hand === h) hand = null;
    };
  });
  $effect(() => hand?.full(lifted));
  $effect(() => {
    if (html !== undefined) page = html;
    else if (given) void given.blob.text().then((t) => (page = t));
    else if (path)
      void import('../media/files').then(({ show, Unshown }) =>
        show(app, thread, path).then(
          async (s) => (page = await s.blob.text()),
          (e) => (why = e instanceof Unshown ? e.why : 'failed'),
        ),
      );
    else why = 'missing';
  });
  /** A still card: the page with the policy as its very first tag (after a doctype, which must come first). */
  const still = $derived.by(() => {
    if (page === null || origin) return '';
    const meta = `<meta http-equiv="Content-Security-Policy" content="${STILL}">`;
    const t = page.trimStart();
    const m = /^<!doctype[^>]*>/i.exec(t);
    return m ? m[0] + meta + t.slice(m[0].length) : meta + page;
  });
  // The card's page speaks only from its own frame, and only these three things (and the pacer's word).
  function heard(e: MessageEvent) {
    if (!frame || e.source !== frame.contentWindow || page === null) return;
    const d = e.data as { lumenCardReady?: unknown; lumenCardHeight?: unknown; lumenCardPace?: { slowed?: unknown; over?: unknown } } | null;
    if (d && d.lumenCardReady === true) frame.contentWindow!.postMessage({ lumenCard: page, theme: document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light', run: hand?.now() }, '*');
    else if (d && typeof d.lumenCardHeight === 'number' && Number.isFinite(d.lumenCardHeight)) told = Math.max(0, Math.min(20000, Math.round(d.lumenCardHeight)));
    else if (d && d.lumenCardPace && typeof d.lumenCardPace === 'object') {
      if (d.lumenCardPace.over === true) hand?.over();
      if (typeof d.lumenCardPace.slowed === 'boolean') slowed = d.lumenCardPace.slowed && !lifted;
    }
  }
  const asked = $derived(Math.max(120, Math.min(900, Math.round(height ?? 0) || 0)));
  const cap = $derived(tall ? 1200 : height ? asked : 600);
  const h = $derived(Math.max(80, Math.min(cap, told || (height ? asked : 240))));
  const over = $derived(told > cap || (!origin && !!height && (height ?? 0) > 600));
</script>

<svelte:window onmessage={heard} />
{#if page !== null}
  <VisualCard {path} icon="vz-html" kind="html" title={title || WM.card} bind:full flush>
    {#snippet keys()}
      {#if origin}
        <button class="vc-k" aria-label={WM.runAgain} data-tip={WM.runAgain} onclick={() => ((told = 0), (slowed = false), run++)}><Icon name="vz-run" size={touch ? 18 : 16} /></button>
      {/if}
    {/snippet}
    {#snippet children(big)}
      {#if origin}
        {#key run}
          <iframe class="vhc" bind:this={frame} title={title || WM.card} src="{origin}/card" sandbox="allow-scripts" referrerpolicy="no-referrer" allow="" style:height={big ? null : `${h}px`}></iframe>
        {/key}
      {:else}
        <iframe class="vhc" title={title || WM.card} sandbox="" srcdoc={still} referrerpolicy="no-referrer" loading="lazy" style:height={big ? null : `${Math.max(80, Math.min(tall ? 1200 : 600, Math.round(height ?? 240) * (tall ? 2 : 1)))}px`}></iframe>
      {/if}
    {/snippet}
    {#snippet foot(big)}
      {#if !origin}<span class="vc-note"><Icon name="vz-lock" size={14} />{WM.cardStill}</span>{/if}
      {#if origin && slowed && !lifted}
        <span class="vc-slow"><span class="vc-slow-w">{WM.cardSlowed}</span><button class="vc-lk" data-tip={WM.cardFullSpeedTip} onclick={() => ((lifted = true), (slowed = false))}>{WM.cardFullSpeed}</button></span>
      {/if}
      {#if !big && (over || tall)}<button class="vc-lk vc-cap" onclick={() => (tall = !tall)}>{tall ? WM.showLess : WM.showMore}</button>{/if}
    {/snippet}
  </VisualCard>
{:else if why}
  <span class="rpic-off" role="note"><Icon name="circle-alert" size={14} /><span class="rp-w">{WM.why[why] ?? WM.why.failed}</span></span>
{/if}
