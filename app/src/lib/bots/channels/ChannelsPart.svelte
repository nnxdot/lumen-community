<script lang="ts">
  // What a bot's Settings show of the world outside Lumen (docs/CHANNELS.md): Telegram, Discord and Slack; its
  // webhooks; its schedules; the repositories it works on. One line in BotSettings.svelte places it. Round 24 (lane
  // botset): one "Outside Lumen" group, the three channels side by side (stacked on a phone; each opens its own setup
  // under them), Schedules and Webhooks a row each; then "Works on code in" as a group of its own.
  import './channels.css';
  import type { Bot, ChannelKind } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import BotHooks from './BotHooks.svelte';
  import BotRepos from './BotRepos.svelte';
  import BotSchedules from './BotSchedules.svelte';
  import ChannelCard from './ChannelCard.svelte';
  import { chans, follow } from './channels.svelte';
  import { WB24 } from '../words-r24-botset';

  let { bot }: { bot: Bot } = $props();
  const app = useApp();
  $effect(() => follow(app, bot.id));
  const KINDS: ChannelKind[] = ['telegram', 'discord', 'slack'];
  const mine = $derived(chans.by[bot.id]);
</script>

<section class="bsg" id="bsec-outside">
  <h3 class="b24gh">{WB24.outside}<small>{WB24.outsideNote}</small></h3>
  <div class="card bbox">
    <div class="chn-list chn3">
      {#each KINDS as k (k)}
        <ChannelCard {bot} kind={k} ch={mine?.channels.find((c) => c.kind === k)} keystore={mine?.keystore ?? true} />
      {/each}
    </div>
    {#if app.has('bot-schedules')}<BotSchedules {bot} />{/if}
    {#if app.has('hooks')}<BotHooks {bot} />{/if}
  </div>
</section>
{#if app.has('bot-repos')}<BotRepos {bot} />{/if}
