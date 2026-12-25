<script lang="ts">
  // One bot in the chat list (round 9's drawing): its face with an on or off dot (the oil's ring while it works), its
  // name (round 14: no "bot" label, every row here is one), when, and on the line under them what it is doing now (working, stuck, waiting for you,
  // asking for a secret) or else the last thing said; its unread count in the bots' colour.
  import type { Bot } from '../protocol/types';
  import { useApp } from '../state/context';
  import { cap } from '../words';
  import BotFace from './BotFace.svelte';
  import { when } from './when';
  import { WBU } from './words-botsui';
  import { WB13 } from './words-r13';

  let { bot, selected = false, onopen }: { bot: Bot; selected?: boolean; onopen: () => void } = $props();
  const app = useApp();
  const working = $derived(bot.on && (bot.run === 'working' || bot.run === 'waiting'));
  const stuckMin = $derived(bot.stuckSince ? Math.max(1, Math.round((app.now - bot.stuckSince) / 60_000)) : 0);
  const n = $derived(bot.unread ? (bot.unreadCount ?? 1) : 0);
  // What it is doing now leads; else what was said last.
  const doing = $derived(
    bot.secret ? { t: WBU.asksSecret(bot.secret.name), tone: 'amber' } : bot.pendingId ? { t: WBU.waiting, tone: 'amber' } : bot.stuckSince && working ? { t: WBU.stuck(stuckMin), tone: 'amber' } : working ? { t: WBU.working, tone: 'work' } : null,
  );
  const line = $derived(WBU.last(bot.last));
  const stand = $derived(!bot.on ? { t: WBU.off, tone: 'off' } : bot.watch.scope !== 'none' ? { t: WB13.watchingShort, tone: 'on' } : null);
  const label = $derived([bot.name, bot.on ? WBU.on : WBU.off, doing?.t ?? line, n ? WBU.unreadN(n) : ''].filter(Boolean).join(', '));
</script>

<button class="brow k" class:sel={selected} class:unr={n > 0} aria-current={selected ? 'page' : undefined} aria-label={label} onclick={onopen}>
  <span class="bav">
    <BotFace {bot} size="row" live={working && !bot.stuckSince} />
    <span class="bdot" class:off={!bot.on} aria-hidden="true"></span>
  </span>
  <!-- Round 14 (Sam's 11): no "bot" label on the Bots page, where every row is a bot. -->
  <span class="bn"><span class="ell bidi">{bot.name}</span></span>
  <time class="bw" class:unr={n > 0}>{bot.last ? when(bot.last.at, app.minute) : ''}</time>
  <span class="bl">
    {#if doing}
      <span class="bdo t-{doing.tone}">{#if doing.tone === 'work'}<span class="dots" aria-hidden="true"><i></i><i></i><i></i></span>{/if}<span class="ell">{doing.t}</span></span>
    {:else if line}
      <!-- Round 13's drawing: its standing state before what was said last (green Watching, grey Off). -->
      {#if stand}<span class="bst t-{stand.tone}">{stand.t}</span>{/if}<span class="ell bidi">{line}</span>
    {:else}
      <span class="ell bnomsg">{WBU.noMessages}</span>
    {/if}
  </span>
  {#if n}<span class="bun" aria-hidden="true">{cap(n)}</span>{/if}
</button>
