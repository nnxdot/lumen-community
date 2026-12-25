<script lang="ts">
  import { effects } from '../effects.svelte';
  import { followList } from './recede';
  import { switchPlace } from '../motion/places';

  // The phone's tab bar, a capsule 24 px from the bottom, with the New key beside it. Inbox and Review carry a 16 px
  // count (POLISH.md 23, lane A): what needs you in amber, what is ready for review in green; 99+ at most. Round 9: Bots
  // between Review and Machines, its count in the bots' colour (BotsTab).
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { W, cap } from '../words';
  import type { Nav } from '../state/app.svelte';
  import BotsTab from '../bots/BotsTab.svelte';
  import { leaveBots, newBot } from '../bots/open';
  import { W18 } from './words-r18';
  import { newHere } from '../places/new-here';
  import './strip18.css';
  import { allUpdates } from '../agents-there/store.svelte';

  const app = useApp();
  let bar = $state<HTMLDivElement>();
  $effect(() => {
    // Reset even when switching places reuses the list element.
    void app.nav;
    void app.inboxScope;
    void app.filter;
    if (bar && effects.moves && !app.sheet && !app.menu) return followList(bar);
  });
  function tabKey(e: KeyboardEvent) {
    if (e.altKey || e.metaKey || e.ctrlKey) return;
    const tabs = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>('[role="tab"]')];
    const at = tabs.indexOf(e.target as HTMLButtonElement);
    if (at < 0) return;
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!step && e.key !== 'Home' && e.key !== 'End') return;
    e.preventDefault();
    e.stopPropagation();
    tabs[e.key === 'Home' ? 0 : e.key === 'End' ? tabs.length - 1 : (at + step + tabs.length) % tabs.length].focus();
  }
  const all: [Nav, string, string][] = [
    ['inbox', 'inbox', W.inbox],
    ['review', 'git-pull-request', W.review],
    ['machines', 'layout-grid', W.more],
  ];
  const tabs = $derived(app.guest ? all.filter(([id]) => id !== 'review') : all);
  // R22: Machines carries the count of updates on her computers (the update key's, agents-there/store.svelte.ts).
  const updates = $derived(allUpdates(app).total);
  const count = (id: Nav) => (id === 'inbox' ? app.needCount : id === 'review' ? app.reviewCount : id === 'machines' ? updates : 0);
</script>

<div class="tabbar" bind:this={bar}>
  <div class="tcap" role="tablist" tabindex="-1" aria-label={W.inbox} onkeydown={tabKey}>
    {#each tabs as [id, icon, label] (id)}
      {#if id === 'machines' && !app.guest}<BotsTab />{/if}
      <button class="k" class:on={app.nav === id && app.view !== 'bots'} role="tab" aria-selected={app.nav === id && app.view !== 'bots'} onclick={() => switchPlace(app, id, () => { leaveBots(app); app.setNav(id); })}><Icon name={icon} size={21} />{label}{#if count(id)}{' '}<i class="tbd" class:chg={id === 'review'}>{cap(count(id))}</i>{/if}</button>
    {/each}
  </div>
  <!-- Round 18 (lane shell, Sam's "change the new thread on mobile too"): the computer's key, the accent with its own
       two-stroke +, no shadow; on Bots it makes a bot, the page's only + (Sam's 01). -->
  {#if !app.guest}
    <button class="new k" aria-label={app.view === 'bots' ? W18.newBot : W.newThread} onclick={() => (app.view === 'bots' ? newBot(app) : void newHere(app))}><svg class="pnplus" viewBox="0 0 14 14" width="16" height="16" aria-hidden="true"><path d="M7 1.5v11M1.5 7h11" /></svg></button>
  {/if}
</div>
