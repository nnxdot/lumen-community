<script lang="ts">
  import { switchPlace } from '../motion/places';

  // Round 14 (Sam's 24, drawing r14-major/o-fold.png): the open Fold's places in one strip across the head of its left
  // page, in place of the 80 px rail. The place shown is a soft key with its name and its count in colour; the others
  // are icon keys with their counts as small badges (what needs you amber, what is ready for review green, the bots'
  // in theirs). Search and New thread at its right. Every place the rail reached is here, in the rail's order.
  //
  // Round 15 (Sam's 4: "it shows text but cut off and half the things are missing"): the strip used to shrink the
  // place shown down to nothing and slide the rest out of view on a page narrower than its keys (a Fold's page is
  // 340 to 520 px, less with Android's larger text). Now every key is whole: the strip measures its room (a
  // ResizeObserver; nothing runs while nothing changes), the place shown loses its name first (its fill and its icon
  // still say it), and then the last places go into More places, a sheet that lists them with their counts.
  import { useApp } from '../state/context';
  import { SCHEDULES } from '../schedules/store.svelte';
  import Icon from '../ui/Icon.svelte';
  import { W, cap } from '../words';
  import type { Nav } from '../state/app.svelte';
  import BotsTab from '../bots/BotsTab.svelte';
  import { leaveBots, newBot, openBots } from '../bots/open';
  import { W18 } from './words-r18';
  import './strip18.css';
  import { CommandMenu } from '../state/lazy.svelte';
  import PSheet from '../screens/compose/PSheet.svelte';
  import { W14 } from './words-r14';
  import { W15 } from './words-r15';
  import './strip15.css';
  import { newHere } from '../places/new-here';

  const app = useApp();
  type Place = Nav | 'bots';
  const rail: [Nav, string, string][] = [
    ['inbox', 'inbox', W.inbox],
    ['review', 'git-pull-request', W.review],
    ['machines', 'layout-grid', W.more],
  ];
  // In the rail's order, Bots before Schedules (or Machines).
  const places = $derived.by(() => {
    if (app.guest) return rail.filter(([id]) => id !== 'review');
    const list: [Place, string, string][] = app.has('schedules') ? [...rail.slice(0, 2), ['schedules', 'calendar-clock', SCHEDULES], ...rail.slice(2)] : [...rail];
    // Bots: the word the Bots tab draws (bots/BotsTab.svelte).
    if (app.has('bots')) list.splice(2, 0, ['bots', 'bot', 'Bots']);
    return list;
  });
  let bots = $state(0);
  const count = (id: Place) => (id === 'inbox' ? app.needCount : id === 'review' ? app.reviewCount : id === 'schedules' ? (app.schedules.looks ?? 0) : id === 'bots' ? bots : 0);
  const on = (id: Place) => (id === 'bots' ? app.view === 'bots' : (app.nav === id || (id === 'machines' && app.nav === 'spend')) && app.view !== 'bots');
  // A horizontal swipe across the tab strip uses the same path as a tap.
  // Row swipes in the list remain reserved for Pin, Done, Snooze and Archive.
  let start: {x:number;y:number} | undefined;
  function swipe(e:TouchEvent) {
    const from = start;
    start = undefined;
    if (!from || e.touches.length || !e.changedTouches.length) return;
    const t = e.changedTouches[0], dx = t.clientX - from.x;
    if (Math.abs(dx) < 56 || Math.abs(dx) < 2 * Math.abs(t.clientY - from.y)) return;
    const current = places.findIndex(([id]) => on(id));
    const next = places[current - Math.sign(dx)];
    if (current >= 0 && next) {
      if (e.cancelable) e.preventDefault();
      void go(next[0]);
    }
  }
  const go = (id: Place) => switchPlace(app,id, () => id === 'bots' ? openBots(app) : (leaveBots(app), app.setNav(id)));

  // The room, and the name of the place shown as it draws (measured in the page's own font and text size).
  const KEY = 40;
  let room = $state(0);
  let named = $state(0);
  let zk: HTMLElement | undefined = $state();
  let meas: HTMLElement | undefined = $state();
  $effect(() => {
    const el = zk,
      m = meas;
    if (!el || !m || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => {
      room = Math.max(0, el.clientWidth - 4);
      named = m.offsetWidth;
    });
    ro.observe(el);
    ro.observe(m);
    return () => ro.disconnect();
  });
  const shownAt = $derived(places.findIndex(([id]) => on(id)));
  const plan = $derived.by(() => {
    const n = places.length;
    // The place shown with its name: 10 + icon 19 + 7 + its words + 12.
    const full = 48 + named;
    if (!room || full + (n - 1) * KEY <= room || shownAt < 0) return { bare: false, keep: places, rest: [] as typeof places };
    if (n * KEY <= room) return { bare: true, keep: places, rest: [] as typeof places };
    // Room for More places, then as many places as fit, the one shown always among them.
    const fit = Math.max(1, Math.floor((room - KEY) / KEY));
    let keep = places.slice(0, fit);
    if (shownAt >= fit) keep = [...places.slice(0, fit - 1), places[shownAt]];
    const rest = places.filter((p) => !keep.includes(p));
    return { bare: true, keep, rest };
  });
  const shownLabel = $derived(shownAt >= 0 ? places[shownAt][2] : '');
  const shownCount = $derived(shownAt >= 0 && places[shownAt][0] !== 'bots' ? count(places[shownAt][0]) : 0);
  const waiting = $derived(plan.rest.reduce((a, [id]) => a + count(id), 0));
  const restTone = $derived(plan.rest.some(([id]) => id !== 'review' && id !== 'bots' && count(id)) ? '' : plan.rest.some(([id]) => id === 'review' && count(id)) ? 'chg' : 'bot');
  let more = $state(false);
  let moreKey: HTMLElement | undefined = $state();

  function menu() {
    void CommandMenu.get();
    app.menu = true;
  }
</script>

<nav class="z14" aria-label={W14.places}>
  <div class="zk" class:bare={plan.bare} bind:this={zk} role="group" aria-label={W14.places}
    ontouchstart={(e)=>{const t=e.touches[0];start=e.touches.length===1 ? {x:t.clientX,y:t.clientY} : undefined;}}
    ontouchend={swipe} ontouchcancel={()=>start=undefined}>
    {#each plan.keep as [id, icon, label] (id)}
      {@const c = count(id)}
      <button class="k" class:on={on(id)} aria-current={on(id) ? 'page' : undefined} aria-label={c ? `${label}, ${c}` : label} onclick={() => go(id)}>
        <span class="pi"><Icon name={icon} size={19} />{#if c && (!on(id) || plan.bare)}<span class="bdg {id === 'review' ? 'chg' : id === 'bots' ? 'bot' : ''}">{cap(c)}</span>{/if}</span>{#if on(id) && !plan.bare}<span class="zl">{label}</span>{#if c && id !== 'bots'}<em class="zc" class:chg={id === 'review'}>{cap(c)}</em>{/if}{:else}<span class="sr">{label}</span>{/if}
      </button>
    {/each}
    <!-- The bots' count, kept here whether their key shows or waits in More places. -->
    <BotsTab rail hide bind:count={bots} />
    {#if plan.rest.length}
      <button class="k zmore" bind:this={moreKey} aria-label={waiting ? W15.morePlacesN(waiting) : W15.morePlaces} aria-haspopup="dialog" aria-expanded={more} onclick={() => (more = true)}>
        <span class="pi"><Icon name="ellipsis" size={19} />{#if waiting}<span class="bdg {restTone}">{cap(waiting)}</span>{/if}</span>
      </button>
    {/if}
    <!-- The name of the place shown, as it would draw beside its icon: measured, never seen. -->
    <span class="zm" aria-hidden="true" bind:this={meas}><span class="zl">{shownLabel}</span>{#if shownCount}<em class="zc">{cap(shownCount)}</em>{/if}</span>
  </div>
  {#if on('inbox')}
    <button class="zb k" aria-label={W.filter} aria-expanded={app.sheet === 'filter'} onclick={() => app.openSheet('filter')}><Icon name="list-filter" size={19} /></button>
  {/if}
  <button class="zb k" aria-label={W.search} onclick={menu}><Icon name="search" size={19} /></button>
  <!-- Round 18: Settings moved to the list's foot, bottom left as on a computer (Sam: "settings in fold should also be
       at the bottom like on pc, not filling all the space at the top"). -->
  <!-- Round 18 (Sam's 01, and "change the new thread on mobile too"): the computer's key, its own two-stroke + (never
       the icon set's: Solar's is a disc, so a disc in a disc), and on Bots it makes a bot, the page's only +. -->
  {#if !app.guest}
    <button class="znew k" aria-label={app.view === 'bots' ? W18.newBot : W.newThread} onclick={() => (app.view === 'bots' ? newBot(app) : void newHere(app))}><svg class="pnplus" viewBox="0 0 14 14" width="14" height="14" aria-hidden="true"><path d="M7 1.5v11M1.5 7h11" /></svg></button>
  {/if}
</nav>
{#if more}
  <!-- On the right page, where every sheet of the open Fold rises (phone.css: none on the left page). -->
  <PSheet title={W15.morePlaces} from={moreKey?.closest('.fd')?.querySelector<HTMLElement>('.half.r') ?? moreKey} onClose={() => (more = false)}>
    {#each plan.rest as [id, icon, label] (id)}
      {@const c = count(id)}
      <button class="mrow k z15r" aria-current={on(id) ? 'page' : undefined} onclick={() => ((more = false), go(id))}><Icon name={icon} size={15} /><span class="ell">{label}</span>{#if c}<span class="bdg z15c {id === 'review' ? 'chg' : id === 'bots' ? 'bot' : ''}">{cap(c)}</span>{/if}</button>
    {/each}
  </PSheet>
{/if}
