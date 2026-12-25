<script lang="ts">
  // THREAD-05: the plan approval card, as the current Lumen's (Interaction.kt PlanApproval): the plan drawn as
  // Markdown, a field to suggest changes, Keep planning (Send changes once something is typed), Approve and build
  // (the thread moves to Auto-edit to build, A), and Approve with Full access, held. Loaded only when a plan waits,
  // with the Markdown renderer.
  import type { RequestPending } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Markdown from '../../markdown/Markdown.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import Beam from '../../ui/Beam.svelte';
  import DenyNote from './DenyNote.svelte';
  import ApprovalContext from '../thread/ApprovalContext.svelte';
  import FullOffer from './FullOffer.svelte';
  import { approvePlan, buildLevel, denyWith } from './qstate.svelte';
  import { accessName } from '../../words';
  import { WK } from '../../words-cards';

  // `apart` (round 10, a computer's thread): the keys in one row under the card, not inside it.
  let { id, pd, phone = false, compact = false, apart = false }: { id: string; pd: RequestPending; phone?: boolean; compact?: boolean; apart?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const name = $derived(app.agentName(s?.agentId));
  const note = $derived((app.notes.get(id) ?? '').trim());
  const level = $derived(s ? buildLevel(s) : undefined);
  const send = () => denyWith(app, id, pd, app.notes.get(id) ?? '');
</script>

{#snippet keys()}
  <div class="keys plankeys">
    {#if note}
      <button class="btn pri k" onclick={send}><Icon name="send" size={15} />{WK.sendChanges}</button>
    {:else}
      <button class="btn pri k" onclick={() => approvePlan(app, id, pd)}><Icon name="play" size={15} />{WK.approve} {#if app.layout === 'computer'}<Kbd k="Ctrl+Shift+A" />{/if}</button>
      <button class="btn out k" onclick={send}>{WK.keepPlanning} {#if app.layout === 'computer'}<Kbd k="Ctrl+Shift+D" />{/if}</button>
      <FullOffer {id} {pd} more={WK.moreApprove} key={WK.approveFull} onAll={() => approvePlan(app, id, pd, true)} />
    {/if}
  </div>
{/snippet}

{#if s}
  <Beam active tone="waiting">
    <div class="plancard" class:ph1={phone} class:compact>
      <div class="plh">
        <Icon name="list-checks" size={phone ? 18 : 16} />
        <span class="pht"><b>{WK.planTitle}</b><small>{compact ? WK.planSub(name) : WK.planRead}{#if level}{' '}<span class="plvl">{WK.approveAt(accessName(level))}</span>{/if}</small></span>
      </div>
      <div class="planbody" tabindex="-1">
        <Markdown thread={id} text={pd.plan ?? ''} />
      </div>
      <div class="plannote"><DenyNote {id} placeholder={WK.suggest} onSend={send} /></div>
      {#if !note}<ApprovalContext {pd} shell={s} planLevel={level ? accessName(level) : undefined} />{/if}
      {#if phone}
        <div class="planfull"><FullOffer {id} {pd} phone more={WK.moreApprove} key={WK.approveFull} onAll={() => approvePlan(app, id, pd, true)} /></div>
      {:else if !apart}
        {@render keys()}
      {/if}
    </div>
  </Beam>
  {#if apart && !phone}{@render keys()}{/if}
{/if}
