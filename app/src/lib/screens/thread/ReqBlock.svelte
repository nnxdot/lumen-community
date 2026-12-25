<script lang="ts">
  // Round 10 (lane r10-thread): a request as the last thing in its thread, on a computer (locked 2026-11-26,
  // keys-close.png). A one-line label with the amber shield; one block on the sidebar's ground with 12 px corners and
  // the amber waiting edge (Beam, tone waiting): the prompt mark, what it asks for in the code face (it wraps; past six
  // lines it folds, with Show all), the copy key, the change of an edit, and "in <folder>" under it. Then one row of
  // 34 px keys: Allow in the accent with A, its arrow a second segment that opens how far it reaches (AllowMenu), and
  // Deny quiet with D. What she would have typed in the request's own field goes in the message box (Composer): sending
  // it denies with those words. Answered, the block stays as a quiet record (ReqRecord).
  import type { RequestPending } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Beam from '../../ui/Beam.svelte';
  import ApprovalActions from './ApprovalActions.svelte';
  import ApprovalContext from './ApprovalContext.svelte';
  import AllowMenu from './AllowMenu.svelte';
  import { AskDiffL } from '../cards/lazy.svelte';
  import { W } from '../../words';
  import { WT10 } from './words-r10';
  import { WKR } from '../../words-cards-req';
  import { reachOf, toolIcon, whatOf, wheresOf } from './req';
  import ReachBlock from './ReachBlock.svelte';
  import ComputerAsk from '../../computer/ComputerAsk.svelte';
  import { WRC } from '../../tools/words-reach-computers';

  let { id, pd }: { id: string; pd: RequestPending } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const name = $derived(app.agentName(s?.agentId));
  const project = $derived(app.project(s?.projectId));
  const what = $derived(whatOf(pd, s?.attention.detail));
  const wheres = $derived(wheresOf(pd));
  const sc = $derived(reachOf(app, id, pd));
  // r22-reach: a reach request's Allow says how far it reaches in its own words.
  const key = $derived(pd.reach ? WRC.allowKey(sc, pd.reach.computer) : sc === 'thread' ? WT10.allowThread : sc === 'project' ? WT10.allowProject(project?.name) : W.allowKey('once'));
  const wants = $derived(pd.reach ? WRC.wants(name, pd.reach.action) : undefined);
  let more = $state(false);
  $effect(() => {
    if (pd.diff?.length) void AskDiffL.get();
  });

  // Past six lines the command folds; Show all opens it whole (UI-RULES rule 13: it is never cut, only folded).
  let cmd: HTMLElement | undefined = $state();
  let long = $state(false);
  let whole = $state(false);
  $effect(() => {
    const el = cmd;
    if (!el || whole || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => (long = el.scrollHeight > el.clientHeight + 1));
    ro.observe(el);
    return () => ro.disconnect();
  });
</script>

{#if pd.computer}<ComputerAsk {id} {pd} big={app.layout !== 'computer'} />{:else}
<div class="r10ask" role="group" aria-label={W.wantsTitle(name, pd.tool, pd.title, pd.addon)}>
  {#if pd.reach && wants}
    <div class="r10lab"><Icon name="shield-alert" size={15} /><span class="bidi">{wants[0]}<span class="rqa">{wants[1]}</span>{wants[2]}<span class="rqa">{pd.reach.computer}</span></span></div>
    <Beam active tone="waiting"><div class="r10blk"><ReachBlock r={pd.reach} /></div></Beam>
  {:else}
  <div class="r10lab"><Icon name="shield-alert" size={15} /><span class="bidi">{W.wantsTitle(name, pd.tool, pd.title, pd.addon)}</span></div>
  <Beam active tone="waiting">
    <div class="r10blk">
      {#if what}<div class="r10cmd">
        <Icon name={toolIcon(pd.tool)} size={15} class="r10pm" />
        <span class="r10cm mono" class:fold={!whole} bind:this={cmd}>{what}</span>
        <button class="ib sm k r10cp" aria-label={pd.command ? W.copyCommand : W.copy} data-tip={W.copy} onclick={() => app.copy(what)}><Icon name="copy" size={15} /></button>
      </div>{/if}
      {#if long || whole}<button class="lk k r10all" aria-expanded={whole} onclick={() => (whole = !whole)}>{whole ? WT10.showLess : WT10.showAll}</button>{/if}
      {#if pd.diff?.length}<div class="r10diff">{#if AskDiffL.c}<AskDiffL.c lines={pd.diff} more={pd.diffMore} phone={app.layout !== 'computer'} />{:else}<div class="adiff" aria-busy="true"></div>{/if}</div>{/if}
      {#each wheres as w (w.k)}<div class="r10in">{#if w.k === 'cwd'}{WT10.in}{' '}{/if}<span class="mono bidi">{w.v}</span></div>{/each}
    </div>
  </Beam>
  {/if}
  <ApprovalContext {pd} shell={s} scope={sc} targetShown={!!pd.reach} />
  <ApprovalActions surface="thread" keyboard={app.layout === 'computer'} decide={() => app.deny()}>
    {#snippet scoped()}<AllowMenu {id} {pd} label={key} onMore={() => (more = true)} />{/snippet}
  </ApprovalActions>
  {#if more && s && s.access !== 'fullAccess' && !pd.reach}
    {#await import('../cards/FullBox.svelte') then M}<div class="r10full"><M.default {id} {pd} label={WKR.allowAll} /></div>{/await}
  {/if}
</div>
{/if}
