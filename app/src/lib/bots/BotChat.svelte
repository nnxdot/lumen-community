<script lang="ts">
  // A bot's conversation as messaging (round 9's drawings): a day's head, the person's messages as bubbles on the
  // right in the accent with their time and a tick once read, the bot's answers on the left as a thread's replies are
  // (round 14: no bubble, its face, name and time over the first of a run), the threads it spoke of as cards under them, what it watches as cards, notices as a small
  // centred line, three dots while it works, what it waits on (a request, a question, a secret), and the one-line
  // message box. Windowed as a thread is. An earlier conversation is read only. Search finds words in this bot's
  // chats and memory; a found message is scrolled to and pointed out.
  import { tick, untrack } from 'svelte';
  import type { AgentEntry, Bot, BotNote, Entry } from '../protocol/types';
  import { useApp } from '../state/context';
  import VList, { type VListApi } from '../ui/VList.svelte';
  import Icon from '../ui/Icon.svelte';
  import MessageBody from '../screens/MessageBody.svelte';
  import PictureView from '../screens/PictureView.svelte';
  import { work } from '../state/work.svelte';
  import { W, KEY_ICON } from '../words';
  import { groupAlerts, liveWorkingNotice } from './chat-alerts';
  import BotFace from './BotFace.svelte';
  import BotNoteLine from './BotNoteLine.svelte';
  import BotComposer from './BotComposer.svelte';
  import ReportReview from './channels/ReportReview.svelte';
  import DiscordBubble from './DiscordBubble.svelte';
  import { discordMessage } from './discord-message';
  import BotBubble from './BotBubble.svelte';
  import BotSecret from './BotSecret.svelte';
  import ThreadCard from './ThreadCard.svelte';
  import QuestionCard from '../screens/cards/QuestionCard.svelte';
  import { WBA } from './words-botask';
  import { bots } from './bots.svelte';
  import { clock, dayHead, sameDay, when } from './when';
  import { WBT } from './words-bots';
  import { WBU } from './words-botsui';
  import VoiceSlot from '../voice/Slot.svelte';
  import { callSpans, inCall } from '../voice/calls';

  let { bot, searching = false, onsearchend }: { bot: Bot; searching?: boolean; onsearchend?: () => void } = $props();
  const app = useApp();
  const b = bots(app);
  const wk = work(app);
  const v = $derived(b.chat);
  const now = $derived(v?.id === bot.threadId);
  const all = $derived(v?.loaded ? v.entries : []);
  const pending = $derived(now ? v?.pending[0] : undefined);
  const working = $derived(now && bot.on && (bot.run === 'working' || bot.run === 'waiting'));
  const quietAgent = $derived(working && !pending && !bot.secret && !bot.stuckSince ? v?.lastAgent : undefined);

  // What the list draws: the answers' parts go under their answer, not as rows; a hand-over leaves no trace; the
  // person never sees "Retried" in a bot's chat (it cannot retry one).
  const parts = $derived.by(() => {
    const m = new Map<string, BotNote>();
    for (const e of all) if (e.type === 'notice' && e.bot?.kind === 'parts' && e.bot.entryId && !e.bot.text) m.set(e.bot.entryId, e.bot);
    return m;
  });
  // Round 9, lane voice: what was said in a call is folded into its call line.
  const spans = $derived(callSpans(all));
  const resolved = $derived(new Set(all.flatMap(e =>
    e.type === 'notice' && e.bot?.kind === 'channel' && e.bot.title === 'Discord receipt' && e.bot.entryId ? [e.bot.entryId] : []
  )));
  const grouped = $derived(groupAlerts(
    all.filter((e) => {
      if (!liveWorkingNotice(e, quietAgent)) return false;
      if (e.type === 'notice' && e.bot?.kind === 'channel' && e.bot.title === 'Discord report' && resolved.has(e.bot.entryId ?? '')) return false;
      if (inCall(e, spans)) return false;
      if (e.type === 'notice') return !(e.bot?.kind === 'parts' && e.bot.entryId && !e.bot.text) && e.notice !== 'retried';
      if (e.type === 'agent') return e.state === 'working' || !!e.text.trim() || e.state === 'failed' || e.steps.length > 0 || parts.has(e.id);
      return e.type === 'user';
    }),
  ));
  const items = $derived(grouped.items);
  // For each row: a day's head above it, whether it starts or ends a run of the same side (round 14, Sam's 20: a bot's
  // run opens with its face, name and time, as an agent's reply does in a thread; the person's run ends with its time),
  // and whether the person's message has been answered (its tick).
  const side = (e: Entry) => (e.type === 'user' ? 'me' : e.type === 'agent' || (e.type === 'notice' && e.bot && ['needs', 'failed', 'finished', 'asked', 'parts'].includes(e.bot.kind)) ? 'bot' : 'mid');
  const marks = $derived.by(() => {
    const m = new Map<string, { day?: string; start: boolean; end: boolean; read: boolean }>();
    let answered = false;
    for (let i = items.length - 1; i >= 0; i--) {
      const e = items[i];
      const prev = items[i - 1];
      const next = items[i + 1];
      if (e.type === 'agent') answered = true;
      m.set(e.id, {
        day: !prev || !sameDay(prev.at, e.at) ? dayHead(e.at, app.minute) : undefined,
        start: !prev || side(prev) !== side(e) || !sameDay(prev.at, e.at),
        end: !next || side(next) !== side(e) || !sameDay(next.at, e.at),
        read: e.type === 'user' && answered,
      });
    }
    return m;
  });
  const lastAgent = $derived(v?.lastAgent?.id);
  // The run whose answer is being written now: its head's face wears the oil's ring.
  const liveStart = $derived.by(() => {
    if (bot.run !== 'working') return null;
    let i = items.findIndex((x) => x.id === lastAgent && x.type === 'agent' && x.state === 'working');
    if (i < 0) return null;
    while (i > 0 && !marks.get(items[i].id)?.start) i--;
    return items[i].id;
  });
  const dots = $derived(working && !pending && !bot.secret);
  // R20-LUMIASK: the question just answered, with what was answered, while the job that asked goes on.
  const asked = $derived(now && working && !pending && b.answered?.threadId === bot.threadId ? b.answered : null);
  // The answer being written now: its typing dots are drawn under it.
  const liveEntry = $derived(items.some((e) => e.type === 'agent' && e.state === 'working'));

  let scroller: HTMLDivElement | undefined = $state();
  let api: VListApi | undefined = $state();
  let composer: { say(t: string): Promise<void> } | undefined = $state();
  let placed = '';
  $effect(() => {
    if (v?.loaded && api && placed !== v.id) {
      placed = v.id;
      const j = untrack(() => b.jump);
      void tick().then(() => {
        if (j && j.threadId === v.id) return reveal(j.entryId);
        api?.toEnd();
        requestAnimationFrame(() => api?.toEnd());
      });
    }
  });
  // A found message: scrolled to and pointed out for a moment.
  let lit = $state<string | null>(null);
  let litT: ReturnType<typeof setTimeout> | undefined;
  function reveal(id: string) {
    id = grouped.parent.get(id) ?? id;
    const i = items.findIndex((x) => x.id === id);
    if (i < 0) return;
    api?.reveal(i);
    lit = id;
    clearTimeout(litT);
    litT = setTimeout(() => (lit = null), 1600);
    b.jump = null;
  }
  $effect(() => {
    const j = b.jump;
    if (j && v?.loaded && v.id === j.threadId && placed === v.id) untrack(() => void tick().then(() => reveal(j.entryId)));
  });
  $effect(() => () => clearTimeout(litT));
  // A mention's message as the engine writes it (BOTS.md): the person's words, with the thread as a card above them;
  // another bot's ask: its words, with who asked.
  const MENTION = /^About the thread “[\s\S]*?” \(thread_id ([^)\s]+)\):\n\n([\s\S]*)$/;
  const ASKED = /^(.+?) asks, for the person:\n\n([\s\S]*)$/;
  function said(text: string): { text: string; thread?: string; from?: string } {
    const m = MENTION.exec(text);
    if (m) return { text: m[2], thread: m[1] };
    const a = ASKED.exec(text);
    if (a) return { text: a[2], from: a[1] };
    return { text };
  }
  const estimate = (e: Entry) => (e.type === 'user' ? 64 : e.type === 'notice' ? 40 : 120);
  // In-chat search: this bot's chats and memory.
  let field: HTMLInputElement | undefined = $state();
  $effect(() => {
    if (searching) void tick().then(() => field?.focus());
  });
  const mine = $derived(b.scope === bot.id && b.hits ? b.hits : []);
  function closeSearch() {
    b.endSearch();
    onsearchend?.();
  }
</script>

<div class="botchat">
  {#if searching}
    <div class="bcsearch">
      <label class="bsearch">
        <Icon name="search" size={15} />
        <input bind:this={field} type="search" placeholder={WBU.searchOne(bot.name)} aria-label={WBU.searchOne(bot.name)} value={b.scope === bot.id ? b.query : ''} oninput={(e) => b.search((e.target as HTMLInputElement).value, bot.id)} onkeydown={(e) => e.key === 'Escape' && (e.stopPropagation(), closeSearch())} autocomplete="off" enterkeyhint="search" />
        <button class="bsx k" aria-label={WBU.closeSearch} onclick={closeSearch}><Icon name="x" size={14} /></button>
      </label>
      {#if b.scope === bot.id && b.query.trim()}
        <div class="bcres" role="list">
          {#if b.hits === null}
            <p class="bnone">{WBU.searching}</p>
          {:else if !mine.length}
            <p class="bnone">{WBU.noHits(b.query.trim())}</p>
          {:else}
            {#each mine as h, i (h.entryId ?? h.file ?? i)}
              <div role="listitem">
                {#if h.threadId}
                  <button class="bhit k" onclick={() => (b.openHit(h), onsearchend?.())}><Icon name={h.threadId === bot.threadId ? 'message-square' : 'clock'} size={15} /><span class="bht"><span class="bhn"><b>{h.threadId === bot.threadId ? WBU.chat : WBU.earlier}</b><time>{when(h.at, app.minute)}</time></span><span class="bhs bidi">{h.snippet}</span></span></button>
                {:else}
                  <div class="bhit mem"><Icon name="bookmark" size={15} /><span class="bht"><span class="bhn"><b class="ell">{WBU.inMemory} · <span class="mono">{h.file}</span></b></span><span class="bhs bidi">{h.snippet}</span></span></div>
                {/if}
              </div>
            {/each}
          {/if}
        </div>
      {/if}
    </div>
  {/if}
  {#if !now && v}
    <div class="botold"><Icon name="clock" size={14} /><span>{WBT.earlier}</span><button class="lk k" onclick={() => b.openChat(bot.threadId)}>{WBT.backToNow}</button></div>
  {/if}
  <div class="db conv bconv" bind:this={scroller}>
    <div class="in">
      {#if v?.loaded && items.length}
        <VList {items} key={(e) => e.id} {estimate} {scroller} {row} follow anchor bind:api label={WBT.chat} />
      {:else if v?.loaded}
        <div class="botempty">
          <BotFace {bot} size="big" />
          <p>{WBT.empty(bot.name)}</p>
          {#if bot.on && !b.paused}
            <div class="keys">
              <button class="btn out k" onclick={() => composer?.say(WBT.whatNeedsMe)}>{WBT.whatNeedsMe}</button>
              <button class="btn out k" onclick={() => composer?.say(WBT.summarize)}>{WBT.summarize}</button>
            </div>
          {/if}
        </div>
      {/if}
      {#if dots && !liveEntry}
        <div class="brun bot end" aria-label={WBU.workingDots(bot.name)} role="status">
          {@render who(bot.run === 'working' && !bot.stuckSince)}
          <div class="bub bb typing" aria-hidden="true"><i></i><i></i><i></i></div>
        </div>
      {/if}
      {#if pending?.type === 'request'}
        <div class="askc t-amber botask">
          <div class="ah"><Icon name="shield-alert" size={15} class="amber" /><b>{W.askCard(bot.name, pending.tool)}</b></div>
          <div class="cmd"><span class="cm wrap">{pending.command ?? pending.path ?? pending.url ?? pending.title ?? ''}</span></div>
          <div class="keys">
            <button class="btn pri allow k" onclick={() => b.answer({ id: pending.id, decision: 'allow', scope: 'once' }, bot)}><Icon name={KEY_ICON.allow} size={15} />{W.allowKey('once')}</button>
            <button class="btn out deny k" onclick={() => b.answer({ id: pending.id, decision: 'deny' }, bot)}><Icon name={KEY_ICON.deny} size={15} />{W.deny}</button>
          </div>
        </div>
      {:else if pending?.type === 'question'}
        <!-- R20-LUMIASK: every question of the card (a thread's card: chips for several, any that apply, Skip), sent
             at once to the bot's job; the message box below is the answer in words. -->
        <div class="r10ask r10card botask" data-botask={pending.id}>
          <div class="r10lab"><Icon name="message-square" size={15} class="r10blu" /><span class="bidi">{WBA.asks(bot.name, 1 + (pending.more?.length ?? 0))}</span></div>
          {#key pending.id}<QuestionCard id={bot.threadId} pd={pending} compact via={b.via(bot)} />{/key}
        </div>
      {:else if asked}
        <div class="r10ask r10card botask botasked" data-botasked={asked.pd.id} role="status">
          <div class="r10lab"><Icon name="check" size={15} class="r10grn" /><span class="bidi">{asked.pd.more?.length ? WBA.asks(bot.name, 1 + asked.pd.more.length) : asked.pd.text}</span></div>
          <p class="bidi botaskw">{asked.skipped ? WBA.skipped(bot.name) : `${WBA.youAnswered}: ${asked.words}`} {WBA.carriesOn(bot.name)}</p>
        </div>
      {/if}
    </div>
  </div>
  {#if wk.viewing}<PictureView />{/if}
  {#if now}
    <div class="cwrap bcwrap">
      {#if bot.secret}<BotSecret {bot} ask={bot.secret} />{/if}
      {#if b.uncertain.get(bot.id)?.thread===bot.threadId}
        <div class="delivery-check" role="status">
          Delivery unconfirmed. Check for the message before retrying.
          <button class="lk k" disabled={app.status!=='open'} onclick={()=>b.openChat(bot.threadId,true)}>Refresh chat</button>
          <button class="lk k" onclick={()=>b.uncertain.delete(bot.id)}>I checked</button>
        </div>
      {:else if b.sending.has(bot.id)}
        <div class="delivery-check" role="status">Sending to {bot.name}…</div>
      {:else if bot.stuckSince || app.status!=='open'}
        <div class="delivery-check" role="status">{app.status!=='open'?'Disconnected. Waiting to reconnect…':'No recent progress. The job may still be running.'}</div>
      {/if}
      <BotComposer {bot} bind:this={composer} />
    </div>
  {/if}
</div>

{#snippet row(e: Entry)}
  {@const mk = marks.get(e.id)}
  {#if mk?.day}<div class="bday"><span>{mk.day}</span></div>{/if}
  {#if e.type === 'user'}
    {@const discord = discordMessage(e)}
    <div class="brun me" class:end={mk?.end} class:lit={lit === e.id}>
      {#if discord}
        <DiscordBubble message={discord} />
        {#if e.attachments?.length}<MessageBody text="" threadId={bot.threadId} files={e.attachments} plain />{/if}
      {:else}
        {@const w = said(e.text)}
        {#if w.thread}<div class="bwhy">{WBU.aboutThread}</div><div class="tcards me"><ThreadCard id={w.thread} /></div>{:else if w.from}<div class="bwhy">{WBU.askedBy(w.from)}</div>{/if}
        <MessageBody text={w.text} threadId={bot.threadId} files={e.attachments} bubble="bmine bidi" plain />
      {/if}
      {#if mk?.end}<div class="btime"><time>{clock(e.at)}</time>{#if mk.read}<Icon name="check" size={14} class="read" />{/if}</div>{/if}
    </div>
  {:else if e.type === 'notice'}
    {#if e.bot?.kind === 'channel' && e.bot.entryId && (e.bot.title === 'Discord report' || e.bot.title === 'Discord receipt')}
      <ReportReview note={e.bot} {bot} at={e.at} />
    {:else if e.bot?.kind === 'call'}
      <VoiceSlot part="entry" {e} {all} {bot} />
    {:else if e.bot && side(e) === 'bot'}
      {@const run = grouped.runs.get(e.id)}
      <div class="brun bot" class:end={mk?.end} class:lit={lit === e.id}>
        {#if mk?.start}{@render who(false, e.at)}{/if}
        <div class="bcol" class:watch-event={!!e.bot.threadId && ['needs','failed','finished'].includes(e.bot.kind)}>
          <BotNoteLine {e} />
          {#if run}
            <details class="watch-history">
              <summary>{run.length} alerts · Last at {clock(run[run.length-1].at)}</summary>
              <div>{#each run as event (event.id)}<time>{clock(event.at)}</time>{/each}</div>
            </details>
          {/if}
        </div>
      </div>
    {:else if e.bot}
      <BotNoteLine {e} />
    {:else}
      <div class="bline"><span class="blp">{W.notice(e.notice, { agent: bot.name, detail: e.detail })}</span></div>
    {/if}
  {:else if e.type === 'agent'}
    <div class="brun bot" class:end={mk?.end} class:lit={lit === e.id}>
      {#if mk?.start}{@render who(e.id === liveStart && !bot.stuckSince, e.at)}{/if}
      <div class="bcol">
        <BotBubble e={e as AgentEntry} parts={parts.get(e.id)} typing={dots && e.state === 'working'} thread={bot.threadId} />
      </div>
    </div>
  {/if}
{/snippet}

{#snippet who(live: boolean, at?: number)}
  <!-- Round 14 (Sam's 20): the bot's face, name and time on top of its run, as an agent's reply in a thread. -->
  <div class="bwho"><BotFace {bot} size="conv" {live} /><b class="ell bidi">{bot.name}</b>{#if at}<time>{clock(at)}</time>{/if}</div>
{/snippet}

<style>.delivery-check{padding:8px 12px;font-size:13px;line-height:1.5;overflow-wrap:anywhere}.delivery-check button{margin-inline-start:6px}</style>
