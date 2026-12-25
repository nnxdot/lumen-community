<script lang="ts">
  // Where a call shows, in every layout (one line in Host, PhoneApp and FoldApp): the call itself (a phone's and a
  // Fold's whole screen, a pop-up on a computer) or, made small, its bar: above a phone's tab bar (or its message box,
  // or the bottom where there is neither), at the foot of a Fold's left page, and on a computer at the foot of the
  // sidebar above the usage card (SideCall.svelte; here only when the sidebar is hidden). Nothing here while no call is on.
  import { tick } from 'svelte';
  import { useApp } from '../state/context';
  import { bots } from '../bots/bots.svelte';
  import { call } from './call.svelte';
  import { WV } from './words-voice';
  import CallScreen from './CallScreen.svelte';
  import CallBar from './CallBar.svelte';

  const app = useApp();
  const bot = $derived(call.bot ? bots(app).find(call.bot) : undefined);
  // The bot was removed during the call: it ends.
  $effect(() => {
    if (call.bot && (app.guest || bots(app).paused || (bots(app).loaded && !bot?.on))) void call.end();
  });
  let place = $state({ left: 16, bottom: 24, width: 358 });
  /** A computer whose sidebar shows: the bar is at its foot (SideCall), not here. */
  let inSide = $state(true);
  /** A Fold: the right page, where the call itself shows. */
  let page = $state<{ left: number; width: number } | undefined>(undefined);
  function measurePage() {
    const r = document.querySelector('.fd .half.r')?.getBoundingClientRect();
    page = app.layout === 'fold' && r ? { left: r.left, width: r.width } : undefined;
  }
  function measure() {
    const vw = window.innerWidth,
      vh = window.innerHeight;
    if (app.layout === 'computer') {
      // Round 10 (the join): the list's foot holds the bar (places/ListFoot.svelte) where the sidebar's did.
      const side = document.querySelector('.win .lst .pl-foot')?.getBoundingClientRect();
      inSide = !!side && side.width > 120;
      return void (place = { left: 10, bottom: 10, width: 300 });
    }
    if (app.layout === 'fold') {
      const rail = document.querySelector('.fd .rail')?.getBoundingClientRect();
      const left = (rail?.right ?? 0) + 12;
      return void (place = { left, bottom: 24, width: Math.min(400, vw / 2 - left - 22) });
    }
    // A phone: above whatever sits at the foot of the page.
    const foot = [...document.querySelectorAll('.ph .tabbar, .ph .pcomp, .ph .bcwrap, .ph .pkeys')].map((x) => x.getBoundingClientRect()).filter((r) => r.height > 0 && r.bottom > vh - 160);
    const top = foot.length ? Math.min(...foot.map((r) => r.top)) : vh - 24;
    place = { left: 12, bottom: Math.max(24, vh - top + 10), width: vw - 24 };
  }
  $effect(() => {
    if (!call.on || call.small || app.layout !== 'fold') return void (page = undefined);
    measurePage();
    window.addEventListener('resize', measurePage);
    return () => window.removeEventListener('resize', measurePage);
  });
  $effect(() => {
    if (!call.on || !call.small) return;
    void app.layout;
    void app.view;
    void app.pstack.length;
    void app.depth;
    void tick().then(() => requestAnimationFrame(measure));
    const r = () => measure();
    window.addEventListener('resize', r);
    return () => window.removeEventListener('resize', r);
  });
  $effect(()=>{ if (call.small) call.stopSharing(); });
</script>

{#if call.on && bot}
  {#if call.small}
    {#if !(app.layout === 'computer' && inSide)}<CallBar {bot} {place} />{/if}
  {:else}
    {#if app.layout === 'computer'}<button class="vscrim pc" aria-label={WV.small} tabindex="-1" onclick={() => (call.small = true)}></button>{/if}
    <CallScreen {bot} {page} />
  {/if}
{/if}
