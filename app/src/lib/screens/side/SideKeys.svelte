<script lang="ts">
  // A reply's own keys (round 9, lane windows), in its bar of keys on a computer and its row of words on a phone:
  // a second opinion on it (from the first other agent, or any of them from a menu when there are several), and
  // sharing it out through the system's share sheet.
  import { replyText } from '../steps/reply-text';
  import { DropdownMenu } from 'bits-ui';
  import type { AgentEntry } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import Menu from '../../ui/Menu.svelte';
  import { askOpinion, opinionAgents, shareText } from './side.svelte';
  import { WSD } from './words-side';

  let { id, e, bar }: { id: string; e: AgentEntry; bar: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const others = $derived(opinionAgents(app, s?.agentId, s?.machineId));
  const can = $derived(app.has('second-opinion') && !s?.sideOf && e.state !== 'working' && !!e.text.trim());
  const ask = (agentId?: string) => askOpinion(app, id, e.id, agentId);
  const share = () => shareText(app, s?.title || WSD.shareReply, replyText(e.text));
  const label = $derived(others[0] ? WSD.opinionFrom(others[0].name) : WSD.opinionSame(app.agentName(s?.agentId)));
</script>

{#if bar}
  {#if can && others.length > 1}
    <Menu label={WSD.secondOpinion} tip={WSD.secondOpinion} cls="mbk k" align="end">
      {#snippet button()}<Icon name="users" size={15} />{/snippet}
      {#each others as a (a.id)}
        <DropdownMenu.Item class="pi" onSelect={() => ask(a.id)}><AgentPic agentId={a.id} size={15} />{WSD.opinionFrom(a.name)}</DropdownMenu.Item>
      {/each}
    </Menu>
  {:else if can}
    <button class="mbk k" aria-label={label} data-tip={others[0] ? label : `${label}|${WSD.opinionSameTip}`} onclick={() => ask(others[0]?.id)}><Icon name="users" size={15} /></button>
  {/if}
  {#if e.text.trim() && e.state !== 'working'}
    <button class="mbk k" aria-label={WSD.shareReply} data-tip={WSD.shareReply} onclick={share}><Icon name="share-2" size={15} /></button>
  {/if}
{:else}
  {#if can}
    <button class="lk k" onclick={() => ask(others[0]?.id)}><Icon name="users" size={13} />{WSD.secondOpinion}</button>
  {/if}
  {#if e.text.trim() && e.state !== 'working'}
    <button class="lk k" onclick={share}><Icon name="share-2" size={13} />{WSD.shareReply}</button>
  {/if}
{/if}
