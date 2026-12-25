<script lang="ts">
  // Round 10 (lane r10-thread): a request once answered stays where it was asked. Round 26 (item 11, Sam: "this could
  // be much better"; drawing 1-notice-head.html, her choice A): it folds into one receipt line the height of a step,
  // with no box and no toast: the shield, "Allowed in <project>", what was allowed in the code face, a small tag for
  // how far it reaches ("Once", "Always, this thread"), Undo where an "Always" can be taken back, and the time. A denial
  // reads the same way in its own words, with what she said instead under it. While the answer waits for a computer that
  // is away (drawing 3-phone-offline.html), the same line shows a clock, "Allowed once", what, where it goes and
  // Cancel: one line per answer (the outbox's own waiting row for it is not drawn, Conversation.svelte).
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { answerId, answersWaiting } from './outwait';
  import type { Away } from '../../offline/away.svelte';
  import { drop, undone, type ReqRec } from './records.svelte';
  import { whatOf } from './req';
  import { receiptOf } from './receipt';
  import { WR26 } from '../../words-r26-thread';
  import { fold as foldIn } from '../steps/fold';

  let { id, r }: { id: string; r: ReqRec } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const project = $derived(app.project(s?.projectId));
  const what = $derived(r.pd.reach ? r.pd.reach.computer : whatOf(r.pd));
  // Where the engine sent her words as her next message (an agent whose answer can't carry them), they are already
  // in the thread: not said twice.
  const said = $derived(!!r.note && !!app.detail?.entries.some((e) => e.type === 'user' && e.at >= r.pd.at && e.text.trim() === r.note));
  // The outbox's entry for this answer, while it waits for the computer (its state is read here, never changed but by
  // Cancel, which the outbox offers).
  const away = $derived(app.away as Away | null);
  const out = $derived(answersWaiting(app.away, id).find((w) => answerId(w) === r.pd.id));
  const computer = $derived(out ? (away?.nameOf(out.machineId) ?? '') : '');
  const rc = $derived(receiptOf(r, { project: project?.name, agent: app.agentName(s?.agentId), what, waits: out ? { state: out.state, maybe: !!out.maybe, computer, why: out.why } : undefined }));
  // What was allowed is cut in its middle where the line is short; then a press opens it whole under the line, on its
  // own lines with a copy key (as a step's long path does, item 13). Its whole is its tip too.
  let cut = $state(false);
  let whole = $state(false);
  function cutWatch(node: HTMLElement) {
    const check = () => (cut = [node, ...node.querySelectorAll<HTMLElement>('.rmd, .rte')].some((x) => x.scrollWidth > x.clientWidth + 1));
    const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(check) : null;
    ro?.observe(node);
    check();
    return { destroy: () => ro?.disconnect() };
  }
  // Undo: an "Always in <project>" is taken back as the Always Allowed list does (project.grantRemove), by the key
  // the engine kept it under: what Always covers where it says (lane helpers), else the request's own words.
  const canUndo = $derived(!out && !r.no && !r.undone && r.scope === 'project' && !!s?.projectId && !r.pd.reach && r.pd.tool !== 'plan');
  let busy = $state(false);
  async function undo() {
    if (!s?.projectId || busy) return;
    busy = true;
    try {
      await app.engine.call('project.grantRemove', { id: s.projectId, tool: r.pd.tool, key: r.pd.always?.trim() || whatOf(r.pd) });
      undone(id, r.pd.id);
      app.say(WR26.undone);
    } catch (e) {
      app.fail(e);
    } finally {
      busy = false;
    }
  }
  async function cancel() {
    if (!out || !away) return;
    if (await away.outbox.cancel(out.sid)) {
      // Never sent: the request is hers to answer again.
      drop(id, r.pd.id);
      if (app.answers.get(id)?.pending?.id === r.pd.id) app.answers.delete(id);
    }
  }
  const clock = (t: number) => new Date(t).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
</script>

<div class="r10rec rrt" data-thread={id} data-confirmation={r.pd.id} class:receipt-fresh={!!r.at && Date.now() - r.at < 500} class:no={r.no} class:waits={!!out} role="group" aria-label={rc.label}>
  <div class="rrl">
    <span class="rri"><Icon name={rc.icon} size={15} /></span>
    <span class="rrs">
      <b class="r10chose" class:no={r.no} role="status">{rc.words}</b>
      {#if rc.obj}
        {@const o = rc.obj}
        {@const tip = o.whole.replaceAll('|', '\u01c0')}
        {#if cut || whole}
          <button class="mono rrw k" class:pth={o.path} class:cut aria-expanded={whole} aria-label={whole ? WR26.hideWhole(o.whole) : WR26.showWhole(o.whole)} data-tip={tip} onclick={() => (whole = !whole)} use:cutWatch>{@render objIn(o)}</button>
        {:else}
          <span class="mono rrw" class:pth={o.path} class:cut data-tip={tip} use:cutWatch>{@render objIn(o)}</span>
        {/if}
      {/if}
      {#if rc.after}<b class="rra">{rc.after}</b>{/if}
      {#if rc.carries}<span class="rrc">{rc.carries}</span>{/if}
    </span>
    {#if rc.tag}<span class="rrtag">{rc.tag}</span>{/if}
    {#if canUndo}<button class="lk k rrk" data-tip={WR26.undoTip} aria-busy={busy} onclick={undo}>{WR26.undo}</button>{/if}
    {#if rc.cancel}<button class="lk k rrk" onclick={cancel}>{WR26.cancel}</button>{/if}
    {#if r.at && !out}<span class="rrtm">{clock(r.at)}</span>{/if}
  </div>
  {#if whole && rc.obj}
    <div class="rwh" transition:foldIn>
      <div class="rwl mono">{#each rc.obj.whole.split('\n') as l, i (i)}<div>{l}</div>{/each}</div>
      <button class="ib sm k rwc" aria-label={WR26.copyWhole} data-tip={WR26.copyWhole} onclick={() => app.copy(rc.obj?.whole ?? '')}><Icon name="copy" size={14} /></button>
    </div>
  {/if}
  {#if rc.sub}<div class="rrsub" class:bad={out?.state === 'refused'}>{rc.sub}</div>{/if}
  {#if r.note && !said}<p class="r10note bidi">{r.note}</p>{/if}
</div>

{#snippet objIn(o: import('./receipt').Cut)}{#if o.head}<span class="rhd">{o.head}</span>{/if}{#if o.mid}<span class="rmd" class:rp={o.path}>{o.path ? '\u200E' + o.mid + '\u200E' : o.mid}</span>{/if}{#if o.tail}<span class="rte">{o.tail}</span>{/if}{/snippet}

<style>
  /* One line the height of a step (27 px, 32 on a phone), in the conversation's column: no box, no ground. */
  .rrt {
    max-width: 600px;
    margin: 2px 0 6px;
  }
  .rrl {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 27px;
    min-width: 0;
    font-size: 13px;
    color: var(--color-m1);
  }
  .rri {
    flex: none;
    display: inline-flex;
    color: var(--color-green);
  }
  .rrt.no .rri {
    color: var(--color-m2);
  }
  .rrt.waits .rri {
    color: var(--color-amber);
  }
  .rrl b {
    flex: none;
    font-weight: 600;
    color: var(--color-tx);
    white-space: nowrap;
  }
  /* The words, what and where: one line, the agent's words giving way first, then the middle of what. */
  .rrs {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    align-items: baseline;
    column-gap: 0.3em;
    overflow: hidden;
    white-space: nowrap;
  }
  /* What was allowed: the code face, cut in its middle where the line is short (its whole in the tip and a press). */
  .rrw {
    flex: 0 100 auto;
    min-width: 0;
    display: flex;
    align-items: baseline;
    overflow: hidden;
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--color-m1);
  }
  /* Cut, it keeps a few characters and its end: the words after it give way then. */
  .rrw.cut {
    min-width: 6.5em;
  }
  .rrl b.rra {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  button.rrw {
    padding: 0;
    border-radius: var(--radius-4);
    background: none;
    text-align: left;
  }
  button.rrw:active {
    transform: none;
  }
  @media (hover: hover) and (pointer: fine) {
    button.rrw:hover {
      text-decoration: underline;
      text-decoration-color: var(--color-ctl);
      text-underline-offset: 3px;
    }
  }
  .rhd {
    flex: none;
  }
  .rmd {
    flex: 0 1000 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }
  /* A path's folders give way from their start, so the ones nearest its end stay. */
  .rmd.rp {
    direction: rtl;
    text-align: left;
    min-width: 1.6ch;
  }
  .rte {
    flex: none;
    max-width: 100%;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }
  .rrc {
    flex: 0 1000 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--color-m2);
  }
  /* Opened: what was allowed in full, each line its own, and its copy key (as a step's long path). */
  .rwh {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin: 0 0 6px 23px;
    padding: 6px 6px 6px 10px;
    border-radius: var(--radius-8);
    background: var(--color-s1);
  }
  .rwl {
    flex: 1;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.5;
    color: var(--color-tx);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .rwc {
    flex: none;
    color: var(--color-m1);
  }
  .rrtag {
    flex: none;
    padding: 1px 8px;
    border-radius: var(--radius-pill);
    background: var(--color-greenbg);
    color: var(--color-green);
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }
  .rrt.no .rrtag,
  .rrt.waits .rrtag {
    background: var(--color-s1);
    color: var(--color-m1);
  }
  .rrk {
    flex: none;
    font-size: 12.5px;
  }
  .rrtm {
    flex: none;
    font-size: 12px;
    color: var(--color-m2);
    font-variant-numeric: tabular-nums;
  }
  /* Where it goes while it waits, under the words (the icon's column left free). */
  .rrsub {
    margin: -2px 0 2px 23px;
    font-size: 12.5px;
    line-height: 1.4;
    color: var(--color-m1);
  }
  .rrsub.bad {
    color: var(--color-red);
  }
  .rrt :global(.r10note) {
    margin: 2px 0 4px 23px;
  }
  :global(.ph) .rrl {
    min-height: 32px;
    font-size: 14px;
  }
  :global(.ph) .rrt {
    max-width: none;
  }
  /* A phone's line is short: the time gives its room to what was allowed and where (its whole on a tap). */
  :global(.ph) .rrtm {
    display: none;
  }
  :global(.ph) .rrw.cut {
    min-width: 5em;
  }
  /* A finger's key is 44 px tall, its words where they are. */
  :global(.ph) .rrk {
    position: relative;
  }
  /* Round 27 (D1): what was allowed, a key once cut, takes a tap 44 px tall on a phone, its words where they are. */
  :global(.ph) .rrs:has(> button.rrw) {
    overflow: clip visible;
  }
  :global(.ph) button.rrw {
    --tap: max(0px, calc((44px - 1lh) / 2));
    padding-block: var(--tap);
    margin-block: calc(-1 * var(--tap));
  }
  :global(.ph) .rrk::after {
    content: '';
    position: absolute;
    inset: -12px -8px;
  }
</style>
