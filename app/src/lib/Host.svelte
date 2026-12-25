<script lang="ts">
  import { controls } from './continuity/controls.svelte';
  import { installSounds } from './notify/sounds.svelte';
  // One running app on one engine: the computer's three columns, or, on a narrower page, the Fold's two pages or
  // the phone's one (each loaded when first needed). On a phone's app it also shows the computer's state: connecting,
  // or a computer it cannot reach.
  import { onMount, untrack } from 'svelte';
  import type { Picked } from './engine';
  import type { App, Layout } from './state/app.svelte';
  import { provideApp } from './state/context';
  import { CommandMenu, Phone, PhoneThread, Fold, Reach, Kit, SettingsDialog, NewPane, NewPage, CtxMenu, SchedulesPlace, ReviewFiles, BotsPage, GitPlace, ProjectsSheets, preloadWhenIdle, SpendPlace, ThreadUsage } from './state/lazy.svelte';
  import { installGitLinks } from './screens/git/link-click';
  import { installContext } from './context/open.svelte';
  import { installKeys } from './keys';
  import { installPlaceKeys } from './places/keys';
  import { closePop } from './places/lazy.svelte';
  import { installShell, reportReady } from './shell';
  import ListColumn from './screens/ListColumn.svelte';
  import Recover from './recover/Recover.svelte';
  import Detail from './screens/Detail.svelte';
  import { desktopShare } from './screens/compose/desktop-share.svelte';
  import PromptReview from './screens/compose/PromptReview.svelte';
  import Toast from './screens/Toast.svelte';
  import { UsagePop, usagePop } from './state/usage.svelte';
  import type { Shell } from './shell/types';
  import { installNotices } from './notify/notices.svelte';
  import { installFilesKeep } from './screens/files/open.svelte';
  import { accentFromShell } from './accent';
  import { effectsFromShell, startEffects } from './effects.svelte';
  import { themeFromShell } from './theme';
  import { afterFirstFrame } from './theme/after-first';
  import { afterFirstPaint } from './screens/thread/first-paint';
  import { materialFromShell } from './window/material.svelte';
  import { desktopApp, windowKeysShown } from './shell/window.svelte';
  import { invoke } from './shell/invoke';
  import { inTauri } from './engine/in-tauri';
  import { listLayout, listOut, listPage, listSide, listW } from './screens/list-side.svelte';
  import ListEdge from './screens/ListEdge.svelte';
  import { installClickClears } from './shell/click-clears';
  import type { Component } from 'svelte';
  import { installLinks } from './preview/links.svelte';
  import { startR9Soon } from './screens/settings/r9-gate';
  import { startHealthSoon } from './screens/settings/health-gate';
  import VoiceSlot from './voice/Slot.svelte';
  import { live as voiceLive } from './voice/slots.svelte';
  import { appNameFrom } from './app-name.svelte';

  let { app, picked, shell, onLeave, search }: { app: App; picked: Picked; shell?: Shell; onLeave?: (why: 'forgot' | 'removed' | 'unpaired' | 'demo') => void; search: URLSearchParams } = $props();
  import { usageRows } from './state/usage.svelte';
  import { tightest } from './usage';
  // svelte-ignore state_referenced_locally
  provideApp(app);
  // Construct state before the template subscribes, including on a cold open.
  // svelte-ignore state_referenced_locally
  const threadControls = controls(app);
  // Host is keyed to this app. Create the inbox before the template subscribes
  // so the first share also updates a window that started without a file.
  // svelte-ignore state_referenced_locally
  const sharedItems = desktopShare(app);
  const widget = (globalThis as typeof globalThis & { LumenHome?: {postMessage(data:string):void} }).LumenHome;
  import { watchIdle } from './screens/compose/idle-compact.svelte';
  $effect(()=>watchIdle(app));
  import { widgetPalette } from './theme/widget';
  import { followAppTheme } from './tools/app-theme';
  let palette = $state.raw<number[] | null>(null);
  $effect(() => {
    if (!widget) return;
    let previous = '';
    const update = () => {
      const style = getComputedStyle(document.documentElement);
      const colors = widgetPalette(key => style.getPropertyValue(key));
      const key = JSON.stringify(colors);
      if (previous === key) return;
      previous = key;
      palette = colors;
    };
    update();
    return followAppTheme(update);
  });
  let lastWidget = '';
  $effect(()=>{
    if (!widget) return;
    const live = !app.demo && !app.guest && app.status==='open';
    const left = live ? usageRows(app).visible.map(u=>tightest(u)?.left).filter(x=>x!==undefined) : [];
    const asks = live ? app.approvalCount : 0;
    const data=JSON.stringify({palette,running:live?app.working:-1,asks,quota:left.length?Math.round(Math.min(...left)):-1});
    if(data===lastWidget)return;
    const timer=setTimeout(()=>{widget.postMessage(data); lastWidget=data},live ? 300 : 0);
    return ()=>clearTimeout(timer);
  });
  startEffects();
  // Round 9's Settings: Hide personal info before the content, then plan limit alerts and What's New (r9-gate).
  // svelte-ignore state_referenced_locally
  startR9Soon(app);
  // HEALTH.md: this app's crash records, and the notices of an error or of Repair by itself (health-gate).
  // svelte-ignore state_referenced_locally
  startHealthSoon(app);
  // For the checkers and the measurements: the state and the mock, read from outside.
  // svelte-ignore state_referenced_locally
  (window as unknown as { __lumen: unknown }).__lumen = { app, get mock() { return picked.mock; }, get ws() { return picked.ws; }, get data() { return picked.data; }, shell, leave: onLeave, cometStats: () => { const turning = document.getAnimations().filter((a) => ['cm-turn', 'seam-fall'].includes((a as CSSAnimation).animationName) && a.playState === 'running'); return { comets: document.querySelectorAll('.comet').length, turning: turning.length, seam: turning.some((a) => (a as CSSAnimation).animationName === 'seam-fall') }; } };

  // The layout by the page's width (UI-RULES.md section 5): a phone under 680 px, an open Fold up to 1,039, a
  // computer from 1,040. Round 10 (lane r10-list): a computer has no sidebar at any width; its places are the strip
  // in the list's title row (places/).
  // Round 11 (lane r11-bar): the desktop app is a computer at any width (its window can be made narrower than 1,040);
  // the width rule is for a phone, an open Fold and a browser. Round 12: the list folds by itself when the window
  // cannot hold it at its least beside what the detail needs (list-side).
  const phoneQ = matchMedia('(max-width: 679.5px)');
  const foldQ = matchMedia('(max-width: 1039.5px)');
  // svelte-ignore state_referenced_locally
  let desktop = desktopApp(search);
  // Commit the desktop dimensions together with the resize notification.
  // A raw vh change can otherwise shorten the transcript one layout before
  // the scroll owner can follow it. Phone keyboards use their own viewport.
  let ReleaseHost = $state.raw<Component | null>(null);
  let winHeight = $state(window.innerHeight);
  const layoutNow = (): Layout => (desktop ? 'computer' : phoneQ.matches ? 'phone' : foldQ.matches ? 'fold' : 'computer');
  // svelte-ignore state_referenced_locally
  app.setLayout(layoutNow());
  $effect(() => {
    // Round 18 (fixa): a phone's and a Fold's first screen is their own list, never Detail's thread pane, so they mark
    // the first frame themselves once it is drawn; without the mark the theme's live module waited for its 4 s
    // fallback (theme/after-first.ts), a timer that fired after the app had gone idle.
    if (app.layout === 'phone') void Phone.get().then(() => afterFirstPaint());
    else if (app.layout === 'fold') void Fold.get().then(() => afterFirstPaint());
  });
  // Round 11: the list hidden (by the person or a narrow window), or shown over the thread while the window is narrow;
  // only where the left column is the thread list. A peek closes when a thread is chosen or a press lands beside it.
  const lay = $derived(listLayout(app));
  $effect(() => {
    const f = lay.fold;
    untrack(() => {
      if (listSide.narrow !== f) [listSide.narrow, listSide.peek] = [f, false];
    });
  });
  const lsOut = $derived(listPage(app) && listOut());
  const lsPeek = $derived(listPage(app) && listSide.narrow && listSide.peek && !listSide.hidden);
  // Round 12: only a thread the person chose; the selection the app moves on by itself (a tab or a place pressed in
  // the peek) leaves it open.
  $effect(() => {
    void app.sel;
    untrack(() => {
      if (app.movedOn !== app.sel) listSide.peek = false;
    });
  });
  // Design pass 2: the peek covers the list's own key, so a press beside it (on the thread) or Esc puts it away too.
  // Listened for only while it shows; Esc is left to an open menu or dialog first.
  $effect(() => {
    if (!lsPeek) return;
    const down = (e: PointerEvent) => {
      if ((e.target as Element | null)?.closest?.('.lst, .pop, [role=dialog], [role=menu]')) return;
      listSide.peek = false;
    };
    const esc = (e: KeyboardEvent) => {
      // One on its way out (Settings just closed, still fading) is no longer the thing Esc belongs to.
      if (e.key !== 'Escape' || e.defaultPrevented || document.querySelector(':is(.pop, [role=dialog], [role=menu]):not([data-state="closed"])')) return;
      e.preventDefault();
      e.stopPropagation();
      listSide.peek = false;
    };
    addEventListener('pointerdown', down, true);
    addEventListener('keydown', esc, true);
    return () => {
      removeEventListener('pointerdown', down, true);
      removeEventListener('keydown', esc, true);
    };
  });
  // ?kit=1: the polish kit's gallery in place of the app (R4-KIT.md), for the checkers and the pictures.
  // svelte-ignore state_referenced_locally
  const kit = search.get('kit') === '1';
  if (kit) void Kit.get();
  // A phone's app: until its first sync it says it is connecting; a computer it cannot reach has a page of its own.
  // REMOTE.md (round 9): with the offline copy (or what it had before the connection dropped), the app shows that.
  const reach = $derived(app.client && !picked.mock?.isDemo && !app.away?.offline ? (app.status === 'unreachable' ? 'unreachable' : !app.info && app.status !== 'open' ? 'connecting' : null) : null);
  $effect(() => {
    if (reach) void Reach.get();
  });
  // Round 10 (lane r10-list): the window's own keys on Windows and Linux on the pages that have no thread's bar to carry
  // them (Schedules, Spending, the Repository), loaded only there.
  // svelte-ignore state_referenced_locally
  const keysHere = windowKeysShown(app.os, search);
  // Round 12: Bots is a view over the place it was opened from, so it wins over Schedules and Spending (Sam's report:
  // Schedules, then Bots, lit Bots and kept "No schedules yet").
  const pageNav = $derived(app.view === 'bots' ? null : app.nav);
  const pageKeys = $derived(keysHere && app.layout === 'computer' && (app.view === 'git' || pageNav === 'schedules' || pageNav === 'spend'));
  let PageKeys = $state.raw<Component | null>(null);
  $effect(() => {
    if (pageKeys && !PageKeys) void import('./window/WindowKeys.svelte').then((m) => (PageKeys = m.default));
  });
  // Schedules (SCHEDULES.md) take the list's and the detail's place, loaded when first opened.
  $effect(() => {
    if (app.nav === 'schedules' && app.layout === 'computer') void SchedulesPlace.get();
    if (app.nav === 'spend' && app.layout === 'computer') void SpendPlace.get();
    if (app.spend.usageOf) void ThreadUsage.get();
  });
  // Settings on a computer is a pop-up over the app, loaded when first opened.
  $effect(() => {
    if (app.settingsTab && app.layout === 'computer') void SettingsDialog.get();
    if (app.newOpen) void (app.layout === 'computer' ? NewPane : NewPage).get();
  });
  $effect(() => {
    // A computer that removed this phone, or a pairing the shell no longer has: back to the Connect screen.
    if (app.client && (app.status === 'removed' || app.status === 'unpaired')) onLeave?.(app.status === 'removed' ? 'removed' : 'unpaired');
  });

  // Only the main app can consent. Demo data, browser fixtures and guest connections stay out.
  $effect(() => {
    const analytics = app.analytics;
    if (!analytics?.enabled || analytics.busy) return;
    if (app.guest) return analytics.pause();
    if (app.status === 'open') untrack(() => analytics.start());
    analytics.observe();
  });
  onMount(() => {
    let disposed = false;
    let remove: (() => void) | undefined;
    void import('./screens/files/peek').then(m => { if (!disposed) remove = m.installPeek(app); });
    return () => { disposed = true; remove?.(); };
  });
  onMount(() => {
    let gone = false;
    if (inTauri() && !app.demo && !picked.mock && !search.has('data')) {
      void import('./analytics/device.svelte').then(async ({ DeviceAnalytics }) => {
        const analytics = new DeviceAnalytics(app);
        await analytics.load();
        if (!gone) app.analytics = analytics;
      }).catch(() => { /* development builds and older shells have no reporting */ });
    }
    const offSounds = installSounds(app);
    // The accent was put on the page before the first paint from the browser's copy; the shell's own wins.
    void accentFromShell(shell);
    void effectsFromShell(shell);
    void themeFromShell(shell);
    // THEMES.md: the theme each device shows, live. Loaded once the first screen is drawn (accent.js put the last look
    // on already, so nothing flashes), so the first script does not carry it.
    let offLooks = () => {};
    let looksGone = false;
    let looksAsked = false;
    const loadLooks = () => {
      if (looksAsked) return;
      looksAsked = true;
      void import('./theme/looks.svelte').then((m) => !looksGone && (offLooks = m.startLooks(app, shell)));
    };
    const offFirst = afterFirstFrame(loadLooks);
    const offLive = afterFirstFrame(() => {
      if (inTauri() && !app.demo && !picked.mock && !search.has('data')) {
        void import('./updates/ReleaseHost.svelte').then((m) => { if (!looksGone) ReleaseHost = m.default; });
      }
    });
    // ADDONS.md (round 19): her add-ons on this device, once the first screen is drawn (addons/screens/store.svelte.ts).
    let offAddons = () => {};
    const offFirstAddons = afterFirstFrame(() => void import('./addons/screens/store.svelte').then((m) => !looksGone && (offAddons = m.startAddons(app))));
    // Round 12: the window's material behind the list, where the shell has one (window/material.svelte.ts).
    void materialFromShell(shell);
    // Round 16: the dither background, fetched only when one is chosen on this device (dots/start.ts), here or in
    // another of the app's windows; for None (the default) nothing more loads.
    const dots = (e?: StorageEvent) => {
      if (e && e.key !== 'lumen.dots') return;
      try {
        if (localStorage.getItem('lumen.dots'))
          void import('./dots/start').then((m) => m.startDots(), () => {});
      } catch { /* storage refused: none */ }
    };
    dots();
    addEventListener('storage', dots);
    const offKeys = installKeys(app);
    const android = window as Window & { LumenAndroid?: unknown; __lumenBack?: () => boolean };
    if (android.LumenAndroid) android.__lumenBack = () => {
      // Bits UI handles its top layer on document. Keep Escape off window,
      // where it would also navigate the page. The viewer owns markup edits.
      const layers = document.querySelectorAll('[data-state="open"]:is(.pop,[role="menu"],[role="dialog"],[role="alertdialog"])');
      if (layers.length && !layers[layers.length - 1]?.classList.contains('picv')) {
        const key = new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', cancelable: true });
        if (!document.dispatchEvent(key)) return true;
      }
      // Read the current stack synchronously. Chromium may skip history entries
      // created without a user gesture or still be traversing a closed sheet.
      if (app.depth || app.sideOverlay || app.settingsTab || app.newOpen) {
        app.back();
        return true;
      }
      if (app.nav !== 'inbox') {
        app.setNav('inbox');
        return true;
      }
      return false;
    };
    const offPlaceKeys = installPlaceKeys(app);
    // The app this Host was given, for its teardown: the page drops its run (and so this prop) before Host goes.
    const here = app;
    // Tooltips load with a mouse's first hover (ui/tips.ts), which they then answer: never on a touch screen, and not
    // in the first script (lane fix: its cap). A tooltip waits 500 ms anyway, so the load is not seen.
    let offTips = () => {};
    const firstOver = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse') return;
      document.removeEventListener('pointerover', firstOver);
      void import('./ui/tips').then((m) => (offTips = m.installTips(e)));
    };
    document.addEventListener('pointerover', firstOver);
    const offFirstOver = () => document.removeEventListener('pointerover', firstOver);
    const offCtx = installContext();
    const offShell = installShell(app.os);
    const offLinks = installLinks(app);
    const offGitLinks = installGitLinks(app);
    // Notices (NOTIFY.md): the thread on screen goes to the shell, a tapped notice opens its thread.
    const offNotices = shell ? installNotices(app, shell) : () => {};
    const offFiles = installFilesKeep(app);
    // Keep the current conversation mounted until the incoming shell is ready.
    let mounted = true;
    const onLayout = () => {
      const next = layoutNow();
      const target = next === 'fold' ? Fold : next === 'phone' ? Phone : null;
      const thread = target && here.sel ? PhoneThread : null;
      if (!target || (target.c && (!thread || thread.c))) return here.setLayout(next);
      void Promise.all([target.get(), thread?.get()]).then(() => {
        if (mounted && layoutNow() === next && target.c) here.setLayout(next);
      });
    };
    for (const q of [phoneQ, foldQ]) q.addEventListener('change', onLayout);
    const onResize = () => {
      listW.win = document.documentElement.clientWidth || innerWidth;
      winHeight = innerHeight;
    };
    onResize();
    window.addEventListener('resize', onResize);
    const offClears = installClickClears();
    // The Tauri shell says what it is: a phone's or a tablet's app is never taken for the desktop one, nor the other
    // way. (A browser's stand-in shell says "host" by default, so only the real one is asked.)
    if (inTauri()) void shell?.info().then((i) => {
      appNameFrom(i.os);
      const d = i.kind === 'host' && (i.os === 'mac' || i.os === 'windows' || i.os === 'linux');
      if (d !== desktop && !search.has('desktop')) {
        desktop = d;
        onLayout();
      }
    }, () => {});
    let hidden = false;
    const wake = () => {
      app.clock();
      if (inTauri() && app.os === 'windows' && hidden !== document.hidden) {
        hidden = document.hidden;
        void invoke('shell_memory_target', { hidden }).catch(() => {});
      }
      // A phone tries its computer again when the app comes to the front (REMOTE.md).
      if (app.client && !document.hidden && app.status === 'unreachable') app.engine.reconnect?.();
    };
    document.addEventListener('visibilitychange', wake);
    if (document.hidden) wake();
    window.addEventListener('focus', wake);
    const down = () => app.input();
    window.addEventListener('pointerdown', down, true);
    void app.connect().then(() => {
      // For the measurements: the first frame that shows the engine's content.
      reportReady();
      requestAnimationFrame(() => performance.mark('lumen:content'));
      if (!search.has('nopreload')) preloadWhenIdle(app.layout);
    });
    return () => {
      if (android.LumenAndroid) delete android.__lumenBack;
      offKeys();
      offPlaceKeys();
      offFirstOver();
      offSounds();
      offTips();
      offCtx();
      offShell();
      offLinks();
      offGitLinks();
      offNotices();
      offFiles();
      mounted = false;
      for (const q of [phoneQ, foldQ]) q.removeEventListener('change', onLayout);
      window.removeEventListener('resize', onResize);
      offClears();
      document.removeEventListener('visibilitychange', wake);
      window.removeEventListener('focus', wake);
      window.removeEventListener('pointerdown', down, true);
      removeEventListener('storage', dots);
      looksGone = true;
      offFirst();
      offLive();
      offLooks();
      // Round 18 (fixa): the list's pop-up is the page's (places/lazy.svelte.ts), so it closes with the app it was
      // opened in, and the next app (after the Connect screen, or a restart) opens with none.
      closePop();
      offFirstAddons();
      offAddons();
      gone = true;
      here.dispose();
    };
  });
</script>

{#if kit}
  {#if Kit.c}<Kit.c />{/if}
{:else if reach && Reach.c}
  <Reach.c mode={reach} {shell} {onLeave} />
{:else if app.layout === 'phone'}
  {#if Phone.c}<Phone.c {shell} {onLeave} />{/if}
{:else if app.layout === 'fold'}
  {#if Fold.c}<Fold.c {shell} {onLeave} />{/if}
{:else}
  <!-- Round 10: two columns, the list and the rest; the grid's first column (the sidebar's, once) stays at 0 so every
       page's own columns are where they were. -->
  <div class="win noside" style:height="{winHeight}px" style:width="{listW.win}px" class:lsout={lsOut} class:lspeek={lsPeek} class:wkeys-page={pageKeys} data-os={app.os} style:--list-w="{lay.w}px">
    <div></div>
    {#if app.view === 'git'}{#if GitPlace.c}<GitPlace.c />{:else}<div style="grid-column: 2 / -1"></div>{/if}{:else if pageNav === 'schedules'}{#if SchedulesPlace.c}<SchedulesPlace.c />{:else}<div style="grid-column: 2 / -1"></div>{/if}{:else if pageNav === 'spend'}{#if SpendPlace.c}<SpendPlace.c />{:else}<div style="grid-column: 2 / -1"></div>{/if}{:else}
    {#if app.review?.columnShown && ReviewFiles.c}<ReviewFiles.c />{:else}{#if app.view === 'bots'}{#if BotsPage.c}<BotsPage.c part="list" />{:else}<div></div>{/if}{:else}<Recover name="The list" fill><ListColumn /></Recover>{/if}{/if}
    {#if !lsOut && !lsPeek}<ListEdge />{/if}
    <Detail />
    {/if}
    {#if app.view === 'git' || pageNav === 'schedules'}<ListEdge />{/if}
    {#if pageKeys && PageKeys}<PageKeys />{/if}
  </div>
  {#if CommandMenu.c}
    <CommandMenu.c />
  {/if}
  {#if SettingsDialog.c}<SettingsDialog.c />{/if}
  {#if usagePop.open && UsagePop.c}<UsagePop.c />{/if}
  <Toast />
  {#if voiceLive.call}<VoiceSlot part="room" />{/if}
{/if}
<!-- Lumen's own right-click menu (POLISH.md 64), in every layout, once it has first opened. -->
{#if CtxMenu.c}<CtxMenu.c />{/if}
<!-- A thread's usage (PANELS-38, lane spend): a dialog on a computer, a sheet on a phone and the Fold. -->
{#if app.spend.usageOf && ThreadUsage.c}<ThreadUsage.c />{/if}
<!-- PROJECTS.md: a project's sheets, in every layout, once one has first opened. -->
{#if ProjectsSheets.c}<ProjectsSheets.c />{/if}
<PromptReview />
{#if app.layout === 'computer' && app.status === 'open'}
  {@const offer = sharedItems.offer}
  {#if offer}
    {#key offer.id}
      {#await import('./screens/compose/DesktopShare.svelte') then m}<m.default {offer} />{/await}
    {/key}
  {/if}
{/if}

{#if threadControls.fallback}{#await import('./continuity/ThreadActions.svelte') then M}<M.default />{/await}{/if}
{#if ReleaseHost}<ReleaseHost />{/if}
