<script lang="ts">
  import { switchPlace } from '../motion/places';

  // Bots as a place of its own (round 9): the phone's tab between Review and Machines, and the Fold's rail item. Its
  // count is the bots' lines and answers not yet seen, in the bots' colour. In the first script, so it is small: it
  // reads the bots (a peek: Lumi is not made by it) when the person first touches or types, and keeps the count from
  // their events, without loading the Bots page.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { cap } from '../words';
  import type { Bot } from '../protocol/types';
  import { backToBots, openBots } from './open';
  import './tab.css';

  // Round 15 (lane phone, 4): the Fold's strip reads the count (`count`) and may hold the key in its More places
  // (`hide`), where the count is still kept.
  let { rail = false, hide = false, count = $bindable(0) }: { rail?: boolean; hide?: boolean; count?: number } = $props();
  const app = useApp();
  let counts = $state<Record<string, number>>({});
  const n = $derived(Object.values(counts).reduce((a, x) => a + x, 0));
  $effect(() => {
    count = n;
  });
  const on = $derived(app.view === 'bots');
  const of = (b: Bot) => (b.unread ? (b.unreadCount ?? 1) : 0);
  function take(list: Bot[]) {
    counts = Object.fromEntries(list.map((b) => [b.id, of(b)]));
  }
  // A thread opened from Bots on a phone, popped: back to Bots (the tab bar shows again only at the list).
  $effect(() => {
    if (!rail && backToBots.armed && app.layout === 'phone' && !app.pstack.length) {
      backToBots.armed = false;
      app.view = 'bots';
    }
  });
  $effect(() => {
    if (!app.has('bots') || app.status !== 'open') return;
    const e = app.engine;
    const off = e.listen((f) => {
      if (f.event === 'bot') counts = { ...counts, [f.data.bot.id]: of(f.data.bot) };
      else if (f.event === 'bots') take(f.data.bots.bots);
      else if (f.event === 'bot.gone') {
        const { [f.data.id]: _, ...rest } = counts;
        counts = rest;
      }
    });
    // Read once the person first touches or types (so a phone's start loads nothing more), then kept by the events.
    let live = true;
    const read = () => {
      window.removeEventListener('pointerdown', read, true);
      window.removeEventListener('keydown', read, true);
      if (live) void e.call('bots.get', { peek: true }).then((s) => live && take(s.bots), () => {});
    };
    window.addEventListener('pointerdown', read, { capture: true, passive: true });
    window.addEventListener('keydown', read, { capture: true, passive: true });
    return () => {
      live = false;
      off();
      window.removeEventListener('pointerdown', read, true);
      window.removeEventListener('keydown', read, true);
    };
  });
</script>

{#if app.has('bots') && !hide}
  {#if rail}
    <button class="k" class:on aria-current={on ? 'page' : undefined} onclick={() => switchPlace(app, 'bots', () => openBots(app))}>
      <span class="pi"><Icon name="bot" size={20} />{#if n}<span class="bdg bot">{cap(n)}</span>{/if}</span>Bots
    </button>
  {:else}
    <button class="k" class:on role="tab" aria-selected={on} onclick={() => switchPlace(app, 'bots', () => openBots(app))}><Icon name="bot" size={21} />Bots{#if n}{' '}<i class="tbd bot">{cap(n)}</i>{/if}</button>
  {/if}
{/if}
