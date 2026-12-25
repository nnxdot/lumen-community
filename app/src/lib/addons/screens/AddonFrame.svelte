<script lang="ts">
  // Round 19, lane addons-screens (ADDONS.md §1.1, §5, Amendment 1): one add-on screen, a pane's or a card's. The page is
  // made here from the synced bundle (frame-doc.ts) and runs in a frame sandboxed with scripts alone (an opaque origin,
  // never allow-same-origin), from a blob: URL this app makes, under the contract's policy; where the shell serves
  // its card origin (the real app: a blob: page would take the app's own policy, which allows no inline script), the
  // same page goes to that origin's host page instead, under its own policy (card.rs, card-csp.txt). Every message is
  // taken only from this frame, and answered by the bridge under the add-on's grants. The theme kit is sent again
  // whenever the look changes: the frame keeps its state. Nothing runs while nothing changes.
  import { onDestroy, onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import { knownShell } from '../../shell/index';
  import type { AddonInfo, PartInfo } from './contract';
  import { answer, Refused, TELLS } from './bridge';
  import { buildKit, iconKeyNow, iconMap } from './kit';
  import { FRAME_SANDBOX, frameDoc } from './frame-doc';
  import { deviceOf, filesOf, onSay } from './store.svelte';
  import { WAS } from './words';

  let {
    addon,
    part,
    threadId = null,
    block,
    fill = false,
    height = $bindable(0),
    onPane,
  }: {
    addon: AddonInfo;
    part: PartInfo;
    threadId?: string | null;
    block?: { text: string; threadId?: string; entryId?: string };
    /** A pane fills its room; a card is as tall as its page asks, to its cap. */
    fill?: boolean;
    height?: number;
    onPane?: (partId: string) => void;
  } = $props();
  const app = useApp();
  const origin = knownShell?.cardOrigin?.() ?? null;
  let frame: HTMLIFrameElement | undefined = $state();
  let src = $state<string | null>(null);
  let why = $state<string | null>(null);
  let doc: string | null = null;
  let blobUrl: string | null = null;
  let iconKey = '';
  let ready = $state(false);
  // A card's height: what its page asks (ResizeObserver inside the frame), to its cap (§3.1: 600, or up to 1200 when
  // the card asks to grow).
  const first = $derived(Math.max(60, Math.min(600, Math.round(part.height ?? 160))));
  let cap = $state(600);
  let told = $state(0);
  $effect(() => {
    if (!fill) height = Math.max(40, Math.min(cap, told || first));
  });

  const stats = ((globalThis as { __lumenAddonFrames?: { refused: number; answered: number } }).__lumenAddonFrames ??= { refused: 0, answered: 0 });

  onMount(() => {
    let gone = false;
    void (async () => {
      try {
        const [files, kit, icons] = await Promise.all([filesOf(app, addon), buildKit(app), iconMap()]);
        if (gone) return;
        iconKey = kit.iconKey;
        const entry = part.entry ?? '';
        if (!entry || files[entry] === undefined) {
          why = WAS.noEntry(entry || '?');
          return;
        }
        doc = frameDoc({ entry, files, kitCss: kit.css, init: { device: deviceOf(app), part: { addonId: addon.id, partId: part.id, kind: part.kind }, ...(block ? { block } : {}), theme: kit.theme, icons } });
        if (origin) src = `${origin}/addon`; // card.rs: the add-on host page, §1.1's exact policy
        else {
          blobUrl = URL.createObjectURL(new Blob([doc], { type: 'text/html' }));
          src = blobUrl;
        }
      } catch (e) {
        if (!gone) why = e instanceof Error ? e.message : WAS.failed;
      }
    })();
    return () => {
      gone = true;
    };
  });

  const post = (m: unknown) => frame?.contentWindow?.postMessage(m, '*');
  /** lumen.thread.open: as a row's press, on each device; a phone's add-on page gives way to it. */
  function openThread(id: string) {
    if (app.layout === 'phone') {
      void import('./page.svelte').then((m) => (m.adp.page = null));
      app.openRow(id);
    } else app.select(id, 'thread');
  }

  async function heard(e: MessageEvent) {
    if (!frame || !frame.contentWindow) return;
    // Only this frame speaks for this add-on: another frame (another add-on, a card, the page itself) is never
    // answered here (§5).
    if (e.source !== frame.contentWindow) return;
    const d = e.data as { lumenAddon?: number; id?: number; op?: string; args?: unknown; lumenCardReady?: boolean } | null;
    if (!d) return;
    // The shell's card origin: its host page asks for the page once.
    if (d.lumenCardReady === true && origin && doc) return post({ lumenCard: doc, theme: document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light' });
    if (d.lumenAddon !== 1 || typeof d.op !== 'string') return;
    if (typeof d.id !== 'number') {
      if (!(TELLS as readonly string[]).includes(d.op)) return;
      const a = (d.args ?? {}) as { height?: number; partId?: string };
      if (d.op === 'ready') ready = true;
      else if (d.op === 'height' && typeof a.height === 'number' && Number.isFinite(a.height)) told = Math.max(0, Math.min(1200, Math.round(a.height)));
      else if (d.op === 'resize' && part.kind === 'card' && typeof a.height === 'number' && Number.isFinite(a.height)) {
        cap = Math.max(cap, Math.min(1200, Math.round(a.height)));
        told = Math.max(told, Math.min(cap, Math.round(a.height)));
      } else if (d.op === 'pane.open' && typeof a.partId === 'string' && addon.parts.some((p) => p.kind === 'pane' && p.id === a.partId)) onPane?.(a.partId);
      return;
    }
    const id = d.id;
    try {
      const ok = await answer({ app, addon, part, threadId, openThread }, d.op, d.args);
      stats.answered++;
      post({ lumenAddon: 1, re: id, ok: ok ?? null });
    } catch (err) {
      stats.refused++;
      post({ lumenAddon: 1, re: id, error: err instanceof Refused ? err.message : err instanceof Error ? err.message.slice(0, 300) : WAS.failed });
    }
  }

  // The look changed: a new kit, in place (Amendment 1). One rebuild per change, after the change has been drawn.
  let pending = false;
  async function restyle() {
    if (pending || !ready) return;
    pending = true;
    await new Promise((r) => requestAnimationFrame(() => r(null)));
    pending = false;
    try {
      const kit = await buildKit(app);
      const icons = kit.iconKey !== iconKey ? await iconMap() : undefined;
      iconKey = kit.iconKey;
      post({ lumenAddon: 1, kit: kit.css, theme: kit.theme, ...(icons ? { icons } : {}) });
    } catch {
      /* the old kit stays */
    }
  }
  onMount(() => {
    const mo = new MutationObserver(() => void restyle());
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'data-mode', 'data-look', 'data-accent', 'data-phos-px', 'style', 'data-look-icons', 'data-look-density', 'data-look-rules', 'data-look-motion', 'data-look-title-case', 'data-look-square'] });
    const look = document.getElementById('lumen-look');
    const mo2 = new MutationObserver(() => void restyle());
    if (look) mo2.observe(look, { childList: true, characterData: true, subtree: true });
    const offSay = onSay((s) => s.addonId === addon.id && (!s.partId || s.partId === part.id) && post({ lumenAddon: 1, say: s.data }));
    return () => {
      mo.disconnect();
      mo2.disconnect();
      offSay();
    };
  });
  // A global pane follows the thread on screen; a thread pane hears its own thread's changes.
  let lastThread: string | null | undefined;
  $effect(() => {
    const t = threadId;
    if (!ready) return;
    if (lastThread === undefined) return void (lastThread = t);
    if (t === lastThread) return;
    lastThread = t;
    if (addon.granted?.threads && (!t || !addon.project || app.shells.get(t)?.projectId===addon.project)) post({ lumenAddon: 1, thread: t ? { id: t, title: app.shells.get(t)?.title ?? '' } : null });
  });
  onDestroy(() => {
    if (blobUrl) URL.revokeObjectURL(blobUrl);
  });
</script>

<svelte:window onmessage={heard} />
{#if why}
  <p class="adf-why" role="note">{why}</p>
{:else if src}
  <iframe
    class="adf"
    class:fill
    bind:this={frame}
    title={`${addon.name} · ${part.title ?? part.id}`}
    {src}
    sandbox={FRAME_SANDBOX}
    referrerpolicy="no-referrer"
    allow=""
    data-addon={addon.id}
    data-part={part.id}
    data-ready={ready ? '' : undefined}
    style:height={fill ? null : `${height}px`}
  ></iframe>
{:else}
  <div class="adf-wait" style:height={fill ? null : `${first}px`} aria-busy="true"></div>
{/if}
