<script lang="ts">
  // r22-reach (docs/REACH.md, drawing r1-real): what a reach request asks, as one block of rows: Computer (online, the
  // same network or through the relay), Agent and model, Project, Level, and "It will be told" with the exact words.
  // The same block in a live request (ReqBlock, in the amber Beam), once answered (ReqRecord, quiet), and on a phone
  // (PRequest). Long names, models and paths are cut with an ellipsis on one line and say themselves whole on hover;
  // the words wrap and fold past six lines.
  import type { ReachAsk } from '../../protocol/types';
  import Icon from '../../ui/Icon.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import { tidyId } from '../../model-name';
  import { WRC } from '../../tools/words-reach-computers';
  import './reach.css';

  let { r }: { r: ReachAsk } = $props();
  const via = $derived(WRC.via(r.via));
  const levelIcon = $derived(r.level === 'plan' ? 'eye' : r.level === 'acceptEdits' ? 'pencil' : r.level === 'auto' ? 'zap' : 'shield-alert');
</script>

<div class="rqb" role="table">
  <div class="rqr" role="row">
    <span class="rql" role="rowheader">{WRC.computer}</span>
    <span class="rqv" role="cell">
      <Icon name={r.os === 'linux' ? 'server' : 'laptop'} size={15} class="rqi" />
      <b class="ell bidi" data-tip={r.computer}>{r.computer}</b>
      <span class="rqst" class:on={r.online}><i aria-hidden="true"></i>{r.online ? WRC.online : WRC.offline}{#if r.online && via}<span class="rqq rqn">{via}</span>{/if}</span>
    </span>
  </div>
  {#if r.action === 'start'}
    <div class="rqr" role="row">
      <span class="rql" role="rowheader">{WRC.agent}</span>
      <span class="rqv" role="cell">
        <AgentPic agentId={r.agentId} size={15} />
        <b class="ell">{r.agentName ?? r.agentId}</b>
        {#if r.model}<span class="rqq ell" data-tip={r.model}>{tidyId(r.model)}</span>{/if}
      </span>
    </div>
    <div class="rqr" role="row">
      <span class="rql" role="rowheader">{WRC.project}</span>
      <span class="rqv" role="cell">
        <Icon name="folder" size={15} class="rqi" />
        {#if r.project}<span class="mono ell rqpath" data-tip={r.project}>{r.project}</span>{:else}<span class="rqq">{WRC.ownFolder}</span>{/if}
      </span>
    </div>
    {#if r.level}
      <div class="rqr" role="row">
        <span class="rql" role="rowheader">{WRC.level}</span>
        <span class="rqv" role="cell">
          <Icon name={levelIcon} size={15} class="rqi" />
          <b>{WRC.levelOf(r.level)}</b>
          <span class="rqq ell rqn">{r.level === 'fullAccess' ? WRC.fullNote : WRC.levelNote}</span>
        </span>
      </div>
    {/if}
  {:else if r.threadTitle}
    <div class="rqr" role="row">
      <span class="rql" role="rowheader">{WRC.thread}</span>
      <span class="rqv" role="cell"><span class="ell bidi" data-tip={r.threadTitle}>{r.threadTitle}</span></span>
    </div>
  {/if}
  {#if r.words}
    <div class="rqr rqw" role="row">
      <span class="rql" role="rowheader">{r.action === 'send' ? WRC.sent : WRC.told}</span>
      <span class="rqt bidi" role="cell">{r.words}</span>
    </div>
  {/if}
</div>
