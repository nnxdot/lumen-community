<script lang="ts">
  import { replyText } from '../steps/reply-text';
  import MessageBody from '../MessageBody.svelte';
  // A side chat's or a second opinion's conversation, and its own message box (THREAD-28, THREAD-29). It is the same in
  // the computer's pane, a phone's page and a window of its own: what the person asked as bubbles, the agent's answers
  // as replies with Use in thread and Copy under each, a request to do more than read with Deny and Allow once, and
  // while it is empty, what it is for and three questions to start with. Round 26 (Sam's 20): its queue, and the
  // thread's own message box under it (Composer with `side`), not a smaller box of its own.
  import { onDestroy, tick } from 'svelte';
  import type * as P from '../../protocol/types';
  import { useApp } from '../../state/context';
  import ApprovalActions from '../thread/ApprovalActions.svelte';
  import ApprovalContext from '../thread/ApprovalContext.svelte';
  import { wheresOf } from '../thread/req';
  import Icon from '../../ui/Icon.svelte';
  import { contextReceipts, helperResults } from '../thread/parts';
  import ContextMarker from '../thread/ContextMarker.svelte';
  import TimelineBreak from '../thread/TimelineBreak.svelte';
  import { isCompaction, markerBefore } from '../thread/timeline';
  import AgentMsg from '../AgentMsg.svelte';
  import { copyText, hasReplyActivity, shareText, sidesOf, useInThread } from './side.svelte';
  import { WSD } from './words-side';
  import { WSP } from '../steps/words-spawn';
  import Composer from '../Composer.svelte';
  import Queued from '../Queued.svelte';
  import Beam from '../../ui/Beam.svelte';
  import { cometColour } from '../../ui/comet';
  import { sideSend } from './side-box';
  import NoticeLine from '../thread/NoticeLine.svelte';
  import AgentQuestions from '../thread/AgentQuestions.svelte';
  import { foldQuestions } from '../thread/agent-questions';
  import { foldSwitches, isSwitch } from '../thread/switches';
  import { W } from '../../words';
  import { WW } from '../../words-work';
  import { WS29 } from './words-r29-side';

  let { owner, side, touch = false }: { owner: string; side: P.ThreadShell; touch?: boolean } = $props();
  const app = useApp();
  const sides = sidesOf(app);
  // svelte-ignore state_referenced_locally
  const sid = side.id;
  const v = sides.hold(sid, true);
  onDestroy(() => sides.release(sid));
  const s = $derived(sides.shell(sid) ?? side);
  const opinion = $derived(s.sideOf?.kind === 'opinion');
  // r19-spawn: a helper the thread's agent started works at its own level: its requests are asked as any thread's.
  const helper = $derived(side.sideOf?.kind === 'helper' || s.sideOf?.kind === 'helper');
  const emptyHelper = $derived(helper && !hasReplyActivity(v));
  const assignment = $derived.by(() => {
    if (!emptyHelper || app.detail?.id !== owner) return;
    const turn = app.detail.entries.findLast(e => e.id === side.sideOf?.entryId);
    if (turn?.type === 'agent') return turn.steps.find(step => step.thread === sid)?.detail;
  });
  const name = $derived(app.agentName(s.agentId));
  const working = $derived(s.run === 'working' || s.run === 'waiting');
  const entries = $derived(v.entries);
  // R29 (137): a side chat's agent changes as a thread's does: its switch shows as the thread's one line.
  const results = $derived(helperResults(entries));
  const receipts = $derived(contextReceipts(entries));
  const visible = $derived(opinion && !v.more ? entries.filter((e, i) => !(i === 0 && e.type === 'user')) : entries);
  const shown = $derived(foldQuestions(foldSwitches(visible)).filter(e =>
    e.type !== 'notice' || e.notice === 'stopped' || (isCompaction(e) && !receipts.attached.has(e.id)) || isSwitch(e)));
  const said = $derived(shown.some((e) => e.type === 'user' || e.type === 'agent'));
  // Another agent than the thread's reads it from what was said, in a session of its own.
  const other = $derived(s.sideOf?.kind === 'chat' && !!app.shells.get(owner) && app.shells.get(owner)?.agentId !== s.agentId);
  const lastAgent = $derived.by(() => {
    for (let i = entries.length - 1; i >= 0; i--) if (entries[i].type === 'agent') return entries[i].id;
    return null;
  });
  const ask = $derived(v.pending.find((p) => p.type === 'request'));
  const ownerTitle = $derived(app.shells.get(owner)?.title || '');

  // Round 26 (Sam's 20): the message box is the thread's own (Composer), given this side thread (side-box.ts).
  let body: HTMLDivElement | undefined = $state();
  // Follows the end while it is in view, as the thread does.
  let atEnd = true;
  function onScroll() {
    if (!body) return;
    atEnd = body.scrollHeight - body.scrollTop - body.clientHeight <= 2;
  }
  $effect(() => {
    void entries.length;
    void v.queue.length;
    const last = v.lastAgent;
    void last?.text.length;
    void last?.steps.length;
    void results;
    if (atEnd && body) void tick().then(() => {
      if (atEnd && body) body.scrollTop = body.scrollHeight;
    });
  });
  async function earlier() {
    if (!body || v.older) return;
    atEnd = false;
    const top = body.scrollTop;
    const height = body.scrollHeight;
    await v.loadOlder();
    await tick();
    if (body) body.scrollTop = top + body.scrollHeight - height;
  }
  /** One of the three questions to start with: sent as it is. Round 26 (Sam's 54): once, however fast it is pressed. */
  let starting = false;
  async function send(words: string) {
    if (starting) return;
    starting = true;
    atEnd = true;
    try {
      await sideSend(app, s, words, [], []);
    } finally {
      starting = false;
    }
  }
  let answering = $state(false);
  async function answer(decision: 'allow' | 'deny') {
    if (!ask || answering) return;
    answering = true;
    try {
      await app.engine.pendingAnswer({ id: ask.id, decision, ...(decision === 'allow' ? { scope: 'once' as const } : {}) });
    } catch (e) {
      app.fail(e);
    } finally {
      answering = false;
    }
  }
</script>

<div class="sdb" class:touch bind:this={body} onscroll={onScroll}>
  {#if !v.loaded && !v.error}
    <div class="sdload" role="status">{WW.loadingThread}</div>
  {:else if v.more && !v.error}
    <div class="sdload">
      <button class="lk k" disabled={v.older} onclick={earlier}>{v.older ? WW.loadingEarlier : WW.earlier}</button>
    </div>
  {/if}
  {#if v.loaded && !v.error && !said && !v.more && !working && !helper && !ask}
    <div class="sdzero">
      <span class="sdzi"><Icon name="messages-square" size={18} /></span>
      <b>{WSD.emptyTitle}</b>
      <p>{other ? WS29.emptyOther(name) : WSD.emptyText(name)}</p>
      <div class="sdsug">
        {#each WSD.suggestions as q (q)}<button class="chip k" onclick={() => send(q)}>{q}</button>{/each}
      </div>
    </div>
  {:else if v.loaded}
    {#if emptyHelper && !v.error && !ask}
      {#if !said && assignment}<div class="msg me sdme"><div class="bub bidi">{assignment}</div></div>{/if}
      <div class="sdload">
        <span role="status">{working ? WSD.answering(name) : 'No helper activity received yet.'}</span>
        <button class="lk k" onclick={() => sides.retry(sid)}>Refresh activity</button>
      </div>
    {:else if !said && !v.error && !ask && working}
      <div class="sdload" role="status">{working ? WSD.answering(name) : WSD.noMessages}</div>
    {/if}
    {#each shown as e, i (e.id)}
      {@const marker = markerBefore(shown[i - 1], e)}
      {#if marker}<TimelineBreak {marker} />{/if}
      {#if e.type === 'user'}
        <div class="msg me sdme"><MessageBody text={e.text} threadId={sid} files={e.attachments} bubble="bidi" plain /></div>
      {:else if e.type === 'agent'}
        <div class="agw sdag">
          <AgentMsg {e} entries={visible} results={results.byReply.get(e.id)} receipts={receipts.byReply.get(e.id)} compacting={s.compacting} threadId={sid} live={e.id === lastAgent && e.state === 'working' && working} />
          {#if e.state !== 'working' && e.text.trim()}
            <div class="sdkeys">
              <button class="lk k" onclick={() => useInThread(app, owner, replyText(e.text))}><Icon name="corner-down-left" size={13} />{WSD.useInThread}</button>
              <button class="lk k" onclick={() => copyText(app, replyText(e.text))}><Icon name="copy" size={13} />{WSD.copy}</button>
              {#if touch}<button class="lk k" onclick={() => shareText(app, opinion ? WSD.opinionTitle(name) : ownerTitle || WSD.sideChat, replyText(e.text))}><Icon name="share-2" size={13} />{WSD.shareReply}</button>{/if}
            </div>
          {/if}
        </div>
      {:else if e.type === 'notice' && e.notice === 'stopped'}
        <div class="note">{WSD.stopped}</div>
      {:else if e.type === 'exchanges'}
        <AgentQuestions {owner} rows={e.rows} />
      {:else if e.type === 'notice' && isCompaction(e)}
        <ContextMarker id={sid} {e} entries={visible} />
      {:else if isSwitch(e)}
        <div class="note sdsw"><NoticeLine {e} text={W.notice(e.notice, { agent: app.agentName(e.agentId ?? s.agentId) })} agentId={s.agentId} /></div>
      {/if}
    {/each}
    {#if ask}
      {@const what = ask.command ?? ask.path ?? ask.url ?? ask.title}
      <div class="askc t-amber sdask">
        <div class="ah"><Icon name="shield-alert" size={15} class="amber" /><b>{W.wantsTitle(name, ask.tool, ask.title, ask.addon)}</b></div>
        <p class="sdaskt">{helper ? WSP.sideAsksText : WSD.sideAsksText}</p>
        {#if what}<div class="cmd"><span class="cm wrap">{what}</span></div>{/if}
        {#each wheresOf(ask) as location (location.k)}
          <div class="mono wrap bidi">{location.k === 'cwd' ? 'in ' : ''}{location.v}</div>
        {/each}
        <ApprovalContext pd={ask} shell={s} />
        <ApprovalActions surface="side" busy={answering} decide={answer} />
      </div>
    {/if}
  {/if}
  {#if v.error}
    <div class="sdload">
      <span role="status">{WW.loadFailed}</span>
      <button class="lk k" onclick={() => sides.retry(sid)}>{W.retry}</button>
    </div>
  {/if}
  {#each v.queue as q (q.id)}<Queued id={sid} {q} shell={s} queue={v.queue} />{/each}
</div>
<div class="sdbox">
  <Beam active={s.run === 'working'} colour={cometColour(s.agentId, app.isBot(s.agentId))}><Composer id={sid} side={{ shell: s, view: v }} /></Beam>
</div>
