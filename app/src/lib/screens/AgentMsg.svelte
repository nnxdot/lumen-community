<script lang="ts">
  // One reply: who wrote it, "Worked for…" with its steps, the text, its plan and the command running now.
  import { replyText } from './steps/reply-text';
  import ContextMarker from './thread/ContextMarker.svelte';
  import type { Entry, AgentEntry, NoticeEntry, Step, Change } from '../protocol/types';
  import { useApp } from '../state/context';
  import Markdown from '../markdown/Markdown.svelte';
  import ReviewChanges from './thread/ReviewChanges.svelte';
  import Face from '../ui/Face.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import BotLabel from '../ui/BotLabel.svelte';
  import { nameColour } from '../faces';
  import { look } from '../look.svelte';
  import Icon from '../ui/Icon.svelte';
  import FailureDetails from './cards/FailureDetails.svelte';
  import ReqRecord from './thread/ReqRecord.svelte';
  import type {ApprovalGroup} from './thread/approved';
  import Steps from './Steps.svelte';
  import { untrack } from 'svelte';
  import { age, duration } from '../time';
  import Daybreak from '../ui/Daybreak.svelte';
  import { plainName } from '../daybreak';
  import { modelWords } from '../model-name';
  import { WQ } from '../words-quiet';
  import { W, dot, firstLetterUpper, n0, stepCounts } from '../words';
  import { WC } from '../words-thread';
  import { withoutOffers } from '../memory-text';
  import SpentLine from '../ui/SpentLine.svelte';
  import HelperReport from './steps/HelperReport.svelte';
  import type { HelperResult } from './thread/parts';
  import Helpers from './steps/Helpers.svelte';
  import ReachCards from './thread/ReachCards.svelte';
  import WaitLine from './steps/WaitLine.svelte';
  import HelpersWait from '../wake/HelpersWait.svelte';
  import StartLine from './StartLine.svelte';
  import { withoutAgents } from './steps/subagents';
  import { groupOpen, liveStep, lone, drawReply, replyMarks, type ReplyPart } from './steps/parts';
  import { keepParts } from './thread/parts-keep';
  import { imageRead, recentPictures } from './steps/image-read';
  import ImageRead from './steps/ImageRead.svelte';
  import { thinkingDetails } from './steps/detail.svelte';
  import { folded, setFold } from './steps/folds.svelte';
  import { fold as foldIn } from './steps/fold';
  import { stepLine } from './steps/stepline';
  import { WR24 } from '../words-r24-reply';
  import Mark from '../ui/Mark.svelte';
  import { WMCP, iconFor, mcpTally } from '../mcp-step';
  import '../tools/icons-tools';
  import { limitOf } from './cards/limit';
  import { quotaWords } from './endcard/quota';
  import QuotaText from './endcard/QuotaText.svelte';
  import { WEC } from '../words-r28-endcard';
  import './endcard/endcard.css';

  // offers: the thread's session holds its project's memory, so the reply's trailing Remember: lines will be taken out
  // when it ends (MEMORY.md); while it streams they are hidden already.
  // began: the agent began writing while this thread was on screen, so its word fades in (POLISH.md 55). The word is
  // plain text in the muted ink (61): the oil's one band is the top bar's.
  let { e, entries, live, review, offers = false, began = false, threadId, receipts, results, approvals, compacting = false }: { approvals?: ApprovalGroup; entries?: readonly Entry[]; review?: Change; results?: HelperResult[]; receipts?: NoticeEntry[]; compacting?: boolean; threadId?: string; e: AgentEntry; live: boolean; offers?: boolean; began?: boolean } = $props();
  const raw = $derived(offers && e.state === 'working' ? withoutOffers(e.text) : e.text);
  // Round 24 (lane reply, Sam's 3): the reply in the order it happened, where the engine kept each step's place among
  // its words (steps/parts.ts); a reply kept before that has no parts and is drawn as it was.
  // Round 29 (lane phone, 141): the parts that did not change are the ones drawn, so a piece that streams draws only
  // the part it grew (thread/parts-keep.ts).
  let partsWas: ReplyPart[] | null = null;
  const marks = $derived(replyMarks(e.steps, { has: !!e.plan?.length, at: e.planAt }, receipts, results));
  // Keep the first Markdown block keyed as t:0 even before the first tool arrives.
  // Older replies with unpositioned work still use the compact fallback.
  const positions = $derived(marks ?? (!e.steps.length && !e.plan?.length && !results?.length ? [] : null));
  const parts = $derived((partsWas = keepParts(partsWas, drawReply(raw, positions, e.state === 'working', e.agentId))));
  // A trailing helper panel can predate the current command. Keep the
  // foreground line visible until new prose or another step supersedes it.
  const foreground = $derived(parts?.findLast(p => p.k !== 'agents' && p.k !== 'result'));
  const text = $derived(parts ? raw : replyText(raw, e.state === 'working'));
  const app = useApp();
  const face = $derived(app.face(e.agentId));
  const bot = $derived(app.isBot(e.agentId));
  const name = $derived(app.agentName(e.agentId));
  // r12-activity (7): what the reply ran on and when it answered, quietly after its name ("GPT-5.6 Sol · High · 6m
  // ago"), from what the engine kept with the reply; what it didn't keep is left out. The time is the app's own age on
  // its own clock, once the reply has ended.
  const meta = $derived(
    [
      // Round 18 (Sam's 02): "Opus 5.5 High", the model by its name and its effort with no dot between.
      modelWords(e.model ? plainName(app.modelName(e.agentId, e.model) ?? "") : undefined, e.effort),
      e.state !== 'working' ? WQ.ago(age(e.at + (e.workedMs ?? 0), app.minute)) : '',
    ].filter(Boolean),
  );
  // Round 26 (item 4): the steps open and fold only by her hand, and her choice is kept for the thread while the app
  // runs (steps/folds.svelte.ts), not in the row the list may unmake. While the turn works, what runs now shows as one
  // live line under the fold.
  let showApprovals = $state(false);
  const tid = $derived(threadId ?? app.detail?.id ?? '');
  const fold = (part: string) => folded(tid, e.id, part);
  // A duration-only step still has a useful line, even before a summary arrives.
  const detailed = (steps: Step[]) => thinkingDetails.on && steps.some(s => s.kind === 'think');
  const expanded = (key: string, steps: Step[]) => groupOpen(key, k => fold(k) ?? detailed(steps));
  // Round 16, lane mcp: and the MCP calls by server ("3 calls to github").
  // Round 23: the MCP calls counted once for the words and the icons, where each counted them again.
  const mcp = $derived(mcpTally(e.steps));
  const counts = $derived([stepCounts(e.steps), ...mcp.map((m) => WMCP.calls(m.n, m.server))].filter(Boolean).join(', '));
  const shown = $derived(withoutAgents(e.steps));
  const picture = $derived(shown.findLast(imageRead));
  const recent = $derived(picture ? recentPictures(shown) : []);
  const open = $derived(expanded('all', shown));
  // The turn's summary (16): "Worked for 6m 41s", then what it read, edited and ran as counted icons; the words whole
  // for a screen reader.
  // r12-activity: while it works on screen, how long so far ("Working · 1m 02s").
  const lead = $derived(e.state === 'working' ? (counts ? (live && app.now - e.at >= 1000 ? dot(W.workingNow, duration(app.now - e.at).replace(/\.\ds$/, 's')) : W.workingNow) : '') : e.workedMs !== undefined ? W.workedFor(duration(e.workedMs)) : e.state === 'stopped' ? W.stopped : '');
  // r18-live: once its words come, a thought (or a tool of the agent's own) shows in the steps as it runs too, where
  // before the list waited for a counted step and a reply that only thought showed its thinking only at the end.
  const worked = $derived(e.state === 'working' ? (counts ? dot(W.workingNow, counts) : text.trim() && shown.length ? W.workingNow : '') : dot(lead, counts));
  // Round 23: one pass over the steps, where there were three.
  const tally = $derived.by(() => {
    const read = new Set<string | undefined>(), edited = new Set<string | undefined>();
    let ran = 0;
    for (const x of e.steps) {
      if (x.kind === 'read') read.add(x.path);
      else if (x.kind === 'edit' || x.kind === 'write') edited.add(x.path);
      else if (x.kind === 'run' && x.state !== 'denied') ran++;
    }
    return { read: read.size, edited: edited.size, ran, mcp };
  });
  // Round 16, lane mcp: one count per server, as the other kinds have one; past two servers they fold into one plug
  // with the total, each server in its tip (the summary's words always name each).
  const mcpCounts = $derived(
    tally.mcp.length <= 2
      ? tally.mcp.map((m) => ({ server: m.server, n: m.n, tip: WMCP.calls(m.n, m.server), pic: iconFor(m.use, look.dark), lumen: m.use.lumen }))
      : [{ server: '', n: tally.mcp.reduce((a, m) => a + m.n, 0), tip: tally.mcp.map((m) => WMCP.calls(m.n, m.server)).join(', '), pic: null, lumen: false }],
  );
  // Its sub-agents have a block of their own (screens/steps/Helpers.svelte). r12-activity: the command it runs now is a
  // row of the list (concept 1), no longer a card of its own below the reply.
  const planDone = $derived(e.plan ? e.plan.filter((p) => p.state === 'done').length : 0);
  // A plan step ticks off (53): seen here, before the page is drawn, so the tick draws in rather than showing at once,
  // the segment turns green and the oil bar slides down to the next step. Only while the agent writes on screen.
  let prevPlan: string[] | null = null;
  let ticked = $state(-1);
  $effect.pre(() => {
    const now = e.plan?.map((p) => p.state) ?? [];
    untrack(() => {
      if (prevPlan && live && now.length === prevPlan.length && document.documentElement.dataset.effects !== 'off' && document.documentElement.dataset.lookMotion !== 'dissolve' && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
        const i = prevPlan.findIndex((st, j) => st === 'doing' && now[j] === 'done');
        if (i >= 0) ticked = i;
      }
      prevPlan = now;
    });
  });
  /** A group's fold: what it did, in the summary's words ("Read 4 files"), or how many steps. */
  function groupWords(g: Step[]): string {
    const active = g.filter(s => s.kind === 'run' && s.state === 'running').length;
    const finished = active ? g.filter(s => s.kind !== 'run' || s.state !== 'running') : g;
    const c = [stepCounts(finished), active ? W.commandsRunning(active) : '', ...mcpTally(g).map((m) => WMCP.calls(m.n, m.server))].filter(Boolean).join(', ');
    if (c) return firstLetterUpper(c);
    // One step the counts don't name (a thought, a search, a tool): its own line, "Thought for 4s", "Searched used_pct".
    if (g.length === 1) {
      const l = stepLine(g[0]);
      return firstLetterUpper([l.verb, l.obj].filter(Boolean).join(' '));
    }
    return WR24.group(g.length);
  }
</script>

{#snippet preview()}
  {#if picture}{#key picture.id}<ImageRead step={picture} thread={tid} {live} {recent} />{/key}{/if}
{/snippet}

<div class="msg ag">
  <div class="who" class:reviewing={!!review}>
    {#if bot}
      <Face size="conv" mark={face.mark} colour={face.colour} {live} seed={e.id + 'w'} />{name}<BotLabel />
    {:else}
      <!-- An agent has no face (ICONS.md): its mark and its name in its colour (POLISH.md 7), at 4.5:1 on white. -->
      <AgentIcon agentId={e.agentId} size={16} /><span class="an" style:color={nameColour(face.colour, look.dark)}>{name}</span>
    {/if}
    <Daybreak model={e.model} compact />
    {#if approvals}
      <button class="k approval-tick" data-thread={tid} data-confirmation={approvals.records[approvals.records.length - 1].pd.id} aria-expanded={showApprovals} aria-label="Approved actions ({approvals.records.length})" data-tip="View approved actions" onclick={() => showApprovals = !showApprovals}>
        <Icon name="check" size={15}/>{approvals.records.length > 1 ? approvals.records.length : ''}
      </button>
    {/if}
    {#if live}{' '}<span class="wk" class:lc-fade={began}>{W.workingWord}</span>{/if}{#if !bot && meta.length}{' '}<span class="wmeta">{meta.join(' · ')}</span>{/if}
    {#if review && e.state === 'done'}<ReviewChanges id={tid} change={review} />{/if}
  </div>
  {#if approvals && showApprovals}
    {#each approvals.records as r (r.pd.id)}<ReqRecord id={tid} {r}/>{/each}
  {/if}
  {#snippet summary()}{lead}{#if tally.read}<span class="ts k-read" data-tip={WC.readN(tally.read)}><Icon name="eye" size={14} />{n0(tally.read)}</span>{/if}{#if tally.edited}<span class="ts k-edit" data-tip={WC.editedN(tally.edited)}><Icon name="pencil" size={14} />{n0(tally.edited)}</span>{/if}{#if tally.ran}<span class="ts k-run" data-tip={WC.ranN(tally.ran)}><Icon name="terminal" size={14} />{n0(tally.ran)}</span>{/if}{#each mcpCounts as m (m.server)}<span class="ts k-mcp" data-mcp={m.server} data-tip={m.tip}>{#if m.pic}<img class="ic mcpi" src={m.pic} alt="" width="14" height="14" draggable="false" />{:else if m.lumen}<Mark class="ic lmk" size={14} />{:else}<Icon name="tl-plug" size={14} />{/if}{n0(m.n)}</span>{/each}{/snippet}
  {#if parts}
    <!-- Round 24: the summary counts the whole reply; under it, the reply's parts in the order they happened. -->
    {#if worked}<div class="wd"><span class="wds" role="img" aria-label={worked}>{@render summary()}</span></div>{/if}
    {#each parts as p (p.key)}
      {#if p.k === 'text'}
        <Markdown entry={e.id+":"+p.key} thread={tid} text={p.text} streaming={e.state === 'working' && p.last} />
      {:else if p.k === 'steps' && lone(p.steps) && (p.last || p.steps[0].kind !== 'run')}
        <!-- Earlier commands stay accessible in place without pinning a full command line. -->
        <div class="wd rg one"><Steps approved={approvals?.steps} thread={tid} {recent} steps={p.steps} live={live && e.state === 'working'} failLog={!(e.state === 'failed' && e.failure?.log?.length)} /></div>
      {:else if p.k === 'steps'}
        {@const o = expanded(p.key, p.steps)}
        {@const gw = groupWords(p.steps)}
        {@const run = !o && foreground === p && e.state === 'working' ? liveStep(p.steps) : undefined}
        <div class="wd rg" class:open={o}>
          <button class="k" aria-expanded={o} onclick={() => setFold(tid, e.id, p.key, !o)}><Icon name="chevron-right" size={13} />{gw}</button>
          {#if o}<div class="fo" transition:foldIn><Steps approved={approvals?.steps} thread={tid} {recent} steps={p.steps} live={live && e.state === 'working'} failLog={!(e.state === 'failed' && e.failure?.log?.length)} /></div>{/if}
          {#if run}<div class="lv" out:foldIn={{ms:210}}><Steps approved={approvals?.steps} thread={tid} {recent} steps={[run]} live={live} /></div>{/if}
        </div>
      {:else if p.k === 'result'}
        <HelperReport result={p.result} />
      {:else if p.k === 'receipt'}
        <ContextMarker id={tid} e={p.notice} {entries} />
      {:else if p.k === 'agents'}
        <Helpers {e} live={e.state === 'working'} />
      {:else if p.k === 'reach'}
        <ReachCards {e} />
      {:else}
        {@render planCard()}
      {/if}
      {#if picture && p.k === 'steps' && p.steps.includes(picture)}{@render preview()}{/if}
    {/each}
    {#if live && !compacting && !receipts?.length && !text.trim() && !shown.length}<StartLine {e} />{/if}
  {:else}
    {#if (worked || detailed(shown)) && shown.length}
      {@const fallback = e.state === 'working' ? W.workingNow : WR24.group(shown.length)}
      {@const run = !open && e.state === 'working' ? liveStep(shown) : undefined}
      <div class="wd" class:open>
        <button class="k" aria-expanded={open} aria-label={worked || fallback} onclick={() => setFold(tid, e.id, 'all', !open)}><Icon name="chevron-right" size={13} />{#if worked}{@render summary()}{:else}{fallback}{/if}</button>
        {#if open}<div class="fo" transition:foldIn><Steps approved={approvals?.steps} thread={tid} {recent} steps={shown} live={live && e.state === 'working'} failLog={!(e.state === 'failed' && e.failure?.log?.length)} /></div>{/if}
        {#if run}<div class="lv" out:foldIn={{ms:210}}><Steps approved={approvals?.steps} thread={tid} {recent} steps={[run]} live={live} /></div>{/if}
      </div>
    {:else if worked}
      <div class="wd"><span class="wds" role="img" aria-label={worked}>{@render summary()}</span></div>
    {/if}
    {@render preview()}
    {#if text}<Markdown entry={e.id} thread={tid} {text} streaming={e.state === 'working'} />{/if}
    {#if live && !compacting && !text.trim() && !((worked || detailed(shown)) && shown.length)}<StartLine {e} />{/if}
    <Helpers {e} live={e.state === 'working'} />
    <!-- r22-reach: the agents it started on her other computers, each a card. -->
    <ReachCards {e} />
    {@render planCard()}
    {#each results ?? [] as result (result.key)}
      <HelperReport {result} />
    {/each}
  {/if}
  {#if live && compacting}<StartLine {e} compacting />{/if}
  {#snippet planCard()}
  {#if e.plan?.length}
    {@const nowAt = e.plan.findIndex((p) => p.state === 'doing')}
    <div class="card plan">
      <div class="ph2">
        <Icon name="list-checks" size={15} /><b>{W.plan}</b>
        <!-- Progress as segments (9, 61): done green, the running one in the accent, the rest grey. -->
        <span class="pseg" aria-hidden="true">
          {#each e.plan as p, i (i)}<i class:d={p.state === 'done'} class:n={p.state === 'doing'} class:tk={i === ticked} class:on={p.state === 'doing' && live}>{#if i === ticked}<b class="segin"></b>{/if}</i>{/each}
        </span>
        <span class="pof">{W.planOf(planDone, e.plan.length)}</span>
      </div>
      {#each e.plan as p, i (i)}
        <div class="pr2" class:now={p.state === 'doing'}>
          {#if p.state === 'doing' && live}<span class="plbar" class:slid={i === ticked + 1}></span>{/if}
          {#if p.state === 'done' && i === ticked}
            <span class="tkw" onanimationend={(ev) => (ev.target as Element).classList.contains('tickin') && (ticked = -1)}><Icon name="loader-circle" size={15} class="spinout" /><Icon name="circle-check" size={15} class="ok tickin" /></span>
          {:else if p.state === 'done'}<Icon name="circle-check" size={15} class="ok" />{:else if p.state === 'doing'}<Icon name={live ? 'loader-circle' : 'circle-pause'} size={15} class={i === ticked + 1 ? 'spinin' : ''} />{:else}<Icon name="circle-dashed" size={15} class="todo" />{/if}
          <span><Markdown thread={tid} text={p.text} /></span>
        </div>
      {/each}
    </div>
  {/if}
  {/snippet}
  {#if e.state === 'failed' && e.failure && e.failureKind === 'limit'}
    <!-- Round 28 (items 112, 118): a reply that ended on the agent's limit is no red block. While the thread is held on
         it, the agent's own words are the limit row of the card above the message box (endcard/EndCard.svelte); an
         earlier one says so quietly here, in the agent's words. Its own log is not the thread's (the engine keeps it). -->
    {#if limitOf(app, app.detail?.id)?.id !== e.id}<div class="limpast" role="note"><Icon name="hourglass" size={14} /><QuotaText text={quotaWords(e) || WEC.pastLimit(name)} /></div>{/if}
  {:else if e.state === 'failed' && e.failure}
    {#if threadId || app.detail?.lastAgent?.id !== e.id || app.shells.get(tid)?.attention.kind !== 'failure' || app.shells.get(tid)?.run !== 'failed' || app.answers.has(tid) || app.detail?.pending.length}
      <div class="card">
        <div class="cmd"><Icon name="circle-x" size={15} class="bad" /><span class="cm wrap">{e.failure.message}</span></div>
        <FailureDetails {e} cause={e.failure.message} />
      </div>
    {/if}
  {/if}
  {#if e.state === 'working'}<WaitLine {e} {threadId} />{:else if !threadId}<HelpersWait {e} />{/if}
  <SpentLine {e} />
</div>

<style>
  .approval-tick { display:inline-flex; align-items:center; gap:2px; color:var(--color-green); font-size:12px; padding:3px; border-radius:var(--radius-6); }
  .approval-tick:hover { background:var(--color-hov); }

  /* r12-activity (concept 1): the summary's counted icons in the one grey, their numbers a step darker. */
  .wd :global(.ts.ts) {
    color: var(--color-m1);
  }
  .wd :global(.ts.ts .ic) {
    color: var(--color-m2);
  }
  /* (7) What it ran on and when, quiet after the name; on a phone it may wrap under the name. */
  .who {
    flex-wrap: wrap;
    row-gap: 2px;
  }
  .who.reviewing { container: reviewed / inline-size; }
  @container reviewed (width < 500px) {
    .wmeta { order: 1; flex-basis: 100%; }
  }
  .wmeta {
    font-weight: 400;
    font-size: 12.5px;
    color: var(--color-m2);
    overflow-wrap: anywhere;
  }
  /* Round 26: what a fold opens is its own block (its margins inside it), so its height is the same as it moves and
     once it stands (item 12); a group of one step is that step's row alone, and a folded group's live line sits
     right under its fold. */
  .fo,
  .lv {
    display: flow-root;
  }
  .msg .wd.one > :global(.tl.qs) {
    margin: 0;
  }
  .msg .lv > :global(.tl.qs) {
    margin: 2px 0 0;
  }
  .wd.rg > .k {
    max-width: 100%;
    overflow-wrap: anywhere;
    text-align: start;
  }
  /* Open, the summary stays plain words (no ground behind it). */
  .wd > :global(.k[aria-expanded='true']) {
    background: none;
  }
</style>
