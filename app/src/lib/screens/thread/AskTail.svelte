<script lang="ts">
  // Round 10 (lane r10-thread): what waits on her at the end of a thread, on a computer, in one family (locked
  // 2026-11-26): a one-line label with its mark, at most one block, then one row of 34 px keys with soft caps, the
  // main key in the accent and the others quiet. A request (ReqBlock), a plan, a secret, a question with choices or
  // several at once, a failure with its fix; each keeps what it holds. A phone and the Fold
  // keep their own (Conversation.svelte).
  import { answerId, answersWaiting } from './outwait';
  import type { Component } from 'svelte';
  import type { RequestPending } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import After from '../After.svelte';
  import ReqBlock from './ReqBlock.svelte';
  import QuestionCard from '../cards/QuestionCard.svelte';
  import QuestionAsk from './QuestionAsk.svelte';
  import SecretCard from '../cards/SecretCard.svelte';
  import SecretName from '../cards/SecretName.svelte';
  import FailFix from '../cards/FailFix.svelte';
  import FailureDetails from '../cards/FailureDetails.svelte';
  import FixKeys from '../cards/FixKeys.svelte';
  import { isCard } from '../cards/qstate.svelte';
  import { W } from '../../words';
  import { WK } from '../../words-cards';

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const v = $derived(app.detail?.id === id ? app.detail : null);
  const name = $derived(app.agentName(s?.agentId));
  const pending = $derived(v?.pending[0]);
  const answered = $derived(app.answers.get(id));
  // Round 26 (item 11): while an answer to the request waits in the outbox, its keys are not drawn again; its receipt
  // line says it waits (ReqRecord).
  const held = $derived(pending?.type === 'request' && answersWaiting(app.away, id).some((w) => answerId(w) === pending.id));
  const kind = $derived(s?.attention.kind);
  const failed = $derived(v?.lastAgent?.state === 'failed' ? v.lastAgent : undefined);
  let PlanCard = $state.raw<Component<{ id: string; pd: RequestPending; compact?: boolean; apart?: boolean }> | null>(null);
  $effect(() => {
    if (pending?.type === 'request' && pending.tool === 'plan' && !PlanCard) void import('../cards/PlanCard.svelte').then((m) => (PlanCard = m.default));
  });
</script>

{#if pending?.type === 'request' && pending.tool === 'plan' && !answered && !held}
  <div class="r10ask r10card">
    <div class="r10lab"><Icon name="list-checks" size={15} class="r10amb" /><span class="bidi">{W.wantsTitle(name, 'plan')}</span></div>
    {#if PlanCard}<PlanCard {id} pd={pending} compact apart />{/if}
  </div>
{:else if pending?.type === 'request' && !answered && !held}
  {#key pending.id}<ReqBlock {id} pd={pending} />{/key}
{:else if pending?.type === 'secret' && !answered}
  <div class="r10ask r10card">
    <div class="r10lab"><Icon name="key-round" size={15} class="r10amb" /><span class="bidi">{WK.needsLead(name)}<SecretName name={pending.name} /></span></div>
    <SecretCard {id} pd={pending} />
  </div>
{:else if pending?.type === 'question' && isCard(pending) && !answered}
  <div class="r10ask r10card">
    <div class="r10lab"><Icon name="message-square" size={15} class="r10blu" /><span class="bidi">{WK.questions(name, 1 + (pending.more?.length ?? 0))}</span></div>
    <QuestionCard {id} pd={pending} compact />
  </div>
{:else if pending?.type === 'question' && !answered}
  <!-- Round 14 (25): each choice a key of its own; the message box is the answer in her own words. -->
  <div class="r10ask r10card">
    <div class="r10lab"><Icon name="message-square" size={15} class="r10blu" /><span class="bidi">{WK.questions(name, 1)}</span></div>
    {#key pending.id}<QuestionAsk {id} pd={pending} />{/key}
  </div>
{:else if kind === 'failure' && !answered && s?.run === 'failed' && failed?.failureKind === 'limit'}
  <!-- Round 28 (item 100 B): the limit is a row of the one card above the message box (endcard/EndCard.svelte). -->
{:else if kind === 'failure' && !answered && s?.run === 'failed' && failed?.failureKind}
  <div class="r10ask r10card">
    <div class="r10lab"><Icon name="circle-x" size={15} class={failed.failureKind === 'offline' || failed.failureKind === 'limit' ? 'r10amb' : 'r10red'} /><span class="bidi">{WK.fail[failed.failureKind](name)}</span></div>
    <div class="r10fix"><FailFix e={failed} head={false} /></div>
    <FixKeys {id} e={failed} compact />
    <FailureDetails e={failed} />
  </div>
{:else if kind === 'failure' && !answered && s?.run === 'failed'}
  <div class="r10ask r10card">
    <div class="r10lab"><Icon name="circle-x" size={15} class="r10red" /><span class="bidi">{s.attention.detail ?? failed?.failure?.message ?? W.failedCard}</span></div>
    <div class="r10keys"><button class="r10key pri k" onclick={() => app.retry(id)}>{W.retry}{#if app.layout === 'computer'}<Kbd k="Ctrl+Shift+Y" />{/if}</button></div>
    <FailureDetails e={failed} cause={s.attention.detail ?? failed?.failure?.message} />
  </div>
{:else if (pending as { type: string } | undefined)?.type === 'addon'}{#await import('../../addons-manage/InstallCard.svelte') then M}<M.default {id} pd={pending as never} />{/await}
{:else if answered && answered.kind !== 'request'}
  <After {id} inThread />
{/if}
