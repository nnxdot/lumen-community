<script lang="ts">
  // r27-computer (Sam's MUST, 2026-12-07: it differs only when someone says so): a thread's or a bot's own setting for
  // using the computer, as one menu: its own level (the default), a lower one for computer use only, or Always ask.
  // For a thread's menu and a bot's settings: see the lane's report for where it mounts.
  import { DropdownMenu } from 'bits-ui';
  import type { Access } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { cu, follow, overrideFor, set } from './store.svelte';
  import { WCU } from './words-r27-computer';
  import './computer.css';

  let { threadId, botId, level }: { threadId?: string; botId?: string; level: Access } = $props();
  const app = useApp();
  $effect(() => follow(app));
  const o = $derived(cu.state ? overrideFor({ threadId, botId }) : undefined);
  const chosen = $derived(o?.alwaysAsk ? 'ask' : (o?.level ?? ''));
  const ORDER: Access[] = ['plan', 'acceptEdits', 'auto', 'fullAccess'];
  const opts = $derived.by(() => {
    const r = ORDER.indexOf(level);
    const lower = (['auto', 'acceptEdits'] as Access[]).filter((a) => ORDER.indexOf(a) < r);
    return [
      { id: '', label: WCU.rowOwn(level), sub: WCU.means[level] ?? '' },
      ...lower.map((a) => ({ id: a, label: WCU.capAt(a), sub: WCU.means[a] })),
      ...(r > 0 ? [{ id: 'plan', label: WCU.rowNever, sub: WCU.rowNeverSub }, { id: 'ask', label: WCU.rowAsk, sub: WCU.alwaysAskLine }] : []),
    ];
  });
  const pick = (id: string) => void set(app, { threadId, botId, level: id === 'ask' || id === '' ? '' : (id as Access), alwaysAsk: id === 'ask' });
</script>

{#if cu.state?.use.on}
  <DropdownMenu.Sub>
    <DropdownMenu.SubTrigger class="pi sub cumrow"><Icon name="square-mouse-pointer" />{WCU.rowLabel}<span class="sp"></span><Icon name="chevron-right" size={14} class="subch" /></DropdownMenu.SubTrigger>
    <DropdownMenu.Portal><DropdownMenu.SubContent class="pop cusub" sideOffset={2} collisionPadding={8} loop>
      {#each opts as x (x.id)}
        <DropdownMenu.Item class="pi tall cumrow" onSelect={() => pick(x.id)}><span class="pi2"><b>{x.label}</b><small>{x.sub}</small></span><span class="sp"></span>{#if x.id === chosen}<Icon name="check" />{/if}</DropdownMenu.Item>
      {/each}
    </DropdownMenu.SubContent></DropdownMenu.Portal>
  </DropdownMenu.Sub>
{/if}
