<script lang="ts">
  // A thread as a conversation. The transcript is windowed: with 5,000 entries only those near the screen exist.
  // While the agent writes, the end stays in view if the person is at the end. A long thread comes in pages: the
  // newest first, older ones as the person scrolls up, the place kept (PROTOCOL-2.md).
  import { quotedPart } from './thread/reply-media';
  import { swipeReply } from './thread/reply-target';
  import { effects } from '../effects.svelte';
  import MessageBody from './MessageBody.svelte';
  import Recover from '../recover/Recover.svelte';
  import Opinions from './side/Opinions.svelte';
  import { findView } from '../newthread/find.svelte';
  import { onMount, tick, untrack, type Snippet } from 'svelte';
  import type { Entry, QueuedMessage, NoticeEntry } from '../protocol/types';
  import { useApp } from '../state/context';
  import VList, { type VListApi } from '../ui/VList.svelte';
  import Icon from '../ui/Icon.svelte';
  import ReviewChanges from './thread/ReviewChanges.svelte';
  import AgentMsg from './AgentMsg.svelte';
  import type { McpAppCard } from '../protocol/types';
  import ContextMarker from './thread/ContextMarker.svelte';
  import TimelineBreak from './thread/TimelineBreak.svelte';
  import { isCompaction, markerBefore, readingHeader, type Marker } from './thread/timeline';
  import { contextReceipts } from './thread/parts';
  import StartLine from './StartLine.svelte';
  import After from './After.svelte';
  import MsgKeys from './MsgKeys.svelte';
  import Offers from './memory/Offers.svelte';
  import Queued from './Queued.svelte';
  import type { OutWaiting } from '../state/app.svelte';
  import SteeredMark from './SteeredMark.svelte';
  import PictureView from './PictureView.svelte';
  import ThreadHead from './ThreadHead.svelte';
  import { botAsides } from '../bots/asides';
  import BotNoteLine from '../bots/BotNoteLine.svelte';
  import VoiceSlot from '../voice/Slot.svelte';
  import { view } from '../state/head.svelte';
  import { work, undoRestore } from '../state/work.svelte';
  import { W, accessName } from '../words';
  import { WW } from '../words-work';
  import { WC } from '../words-thread';
  // Round 9, lane cards: the cards that wait on the person, in the thread too: a plan (loaded when one waits), an
  // edit's change, Deny's words and Full access, several questions and Skip, a secret, a failure that names its fix,
  // and Resume after the engine restarted.
  import QuestionCard from './cards/QuestionCard.svelte';
  import SecretCard from './cards/SecretCard.svelte';
  import FailFix from './cards/FailFix.svelte';
  import FailureDetails from './cards/FailureDetails.svelte';
  import FixKeys from './cards/FixKeys.svelte';
  import ComputerLive from '../computer/ComputerLive.svelte';
  import type { Component } from 'svelte';
  import type { RequestPending } from '../protocol/types';
  import { isCard } from './cards/qstate.svelte';
  import { WK } from '../words-cards';
  // Round 10 (lane r10-thread): on a computer the conversation has no head (the bar names the thread), sits on the
  // message box (anchored to the bottom, styles/r10-thread.css), ends with what waits on her in one family (AskTail),
  // and keeps each answered request where it was asked (ReqRecord).
  import AskTail from './thread/AskTail.svelte';
  import HelperReport from './steps/HelperReport.svelte';
  import { helperResults, type HelperResult, quietPart } from './thread/parts';
  import QuestionAsk from './thread/QuestionAsk.svelte';
  import ReqBlock from './thread/ReqBlock.svelte';
  import ReqRecord from './thread/ReqRecord.svelte';
  import RecordKeeper from './thread/RecordKeeper.svelte';
  import NoticeLine from './thread/NoticeLine.svelte';
  import AgentQuestions from './thread/AgentQuestions.svelte';
  import { foldQuestions, type ExchangeGroup } from './thread/agent-questions';
  import { foldSwitches } from './thread/switches';
  import { approvalGroups } from './thread/approved';
  import { records, type ReqRec } from './thread/records.svelte';
  import { answerId, answersWaiting, type AnswerWaits } from './thread/outwait';
  import { isSendKey, sentNow } from '../ui/follow';
  import { WR24 } from '../words-r24-reply';

  import './thread/reading.css';
  let { id, onreading, dock = $bindable() }: { id: string; dock?: Snippet; onreading?: (active: boolean) => void } = $props();
  const app = useApp();
  let appCards = $state.raw<McpAppCard[]>([]);
  $effect(() => {
    appCards = [];
    if (app.guest || !app.has('mcp-gateway')) return;
    const threadId = id;
    let seq = 0;
    const refresh = () => {
      const n = ++seq;
      void app.engine.call('mcp.apps', { threadId }).then(
        r => { if (seq === n) appCards = r.cards; },
        () => { if (seq === n) appCards = []; },
      );
    };
    refresh();
    const stop = app.engine.listen(f => { if (f.event === 'mcp') refresh(); });
    return () => { ++seq; stop(); };
  });
  const wk = work(app);
  const s = $derived(app.shells.get(id));
  const v = $derived(app.detail?.id === id ? app.detail : null);
  const name = $derived(app.agentName(s?.agentId));
  const parent = $derived(s?.forkedFrom ? app.shells.get(s.forkedFrom.threadId) : undefined);

  // The thread's head (POLISH.md 15) is the first row, so it scrolls away with the transcript and stays windowed.
  type Item = { k: 'result'; result: HelperResult } | { k: 'e'; e: Entry | ExchangeGroup; marker?: Marker } | { k: 'tail' } | { k: 'q'; q: QueuedMessage } | { k: 'w'; w: OutWaiting } | { k: 'more' } | { k: 'from' } | { k: 'head' } | { k: 'rec'; r: ReqRec } | { k: 'start' };
  // What waits in the outbox for this thread: the same empty list while nothing waits, so the offline module arriving
  // a while after the start draws nothing again (lane fix: an idle page drew a frame then).
  const NONE: never[] = [];
  const NONE_R: ReqRec[] = [];
  const pc = $derived(app.layout === 'computer');
  // Round 26 (item 11): an answered request is one receipt line where it was asked, on every device (a phone's was a
  // green box under the thread with "Back to the inbox" over it).
  const approved = $derived(approvalGroups(v?.entries ?? [], records.get(id) ?? NONE_R,
    new Set(answersWaiting(app.away,id).map(w => answerId(w)).filter((x): x is string => !!x))));
  const recs = $derived(approved.separate);
  // What waits in the outbox, less the answers whose receipt line already says they wait (one line per answer, never
  // a second copy as a waiting message: her 33-phone-thread.png).
  const waiting = $derived.by(() => {
    const w = app.away?.waitingIn?.(id)?.filter((x) => !(x.method === 'pending.answer' && typeof (x as AnswerWaits).params?.id === 'string'));
    return w?.length ? w : NONE;
  });
  const results = $derived(helperResults(v?.entries ?? NONE));
  const asides = $derived(botAsides(v?.entries ?? NONE));
  const receipts = $derived(contextReceipts(v?.entries ?? NONE));
  const items: Item[] = $derived.by(() => {
    if (!v) return [];
    // Round 14 (lane r14-phone, Sam's 18): a phone's and a Fold's thread has its title and state in the bar, no head.
    const out: Item[] = [];
    if (v.more) out.push({ k: 'more' });
    else if (s?.forkedFrom) out.push({ k: 'from' });
    // Each answered request after the entries that were there when it was asked.
    let r = 0, h = 0;
    let previous: Entry | ExchangeGroup | undefined;
    // Round 17 (Sam's 14): a switch's notices are one line (thread/switches.ts).
    for (const e of foldQuestions(foldSwitches(v.entries))) {
      // A completion can share a millisecond with the notice that woke the parent.
      const wake = e.type === 'notice' && e.notice === 'helpers-told';
      while (h < results.between.length && (results.between[h].at < e.at || (wake && results.between[h].at === e.at))) {
        out.push({ k: 'result', result: results.between[h++] });
      }
      while (r < recs.length && recs[r].pd.at < e.at) out.push({ k: 'rec', r: recs[r++] });
      // r16-answer: a part of a reply that ended at her words before it had said anything is drawn as nothing.
      if (e.type === 'notice' && (receipts.attached.has(e.id) || asides.nested.has(e.id))) continue;
      if (e.type === 'agent' && quietPart(e) && !appCards.some(c => c.entryId === e.id) && !receipts.byReply.has(e.id) && !results.byReply.has(e.id)) continue;
      out.push({ k: 'e', e, marker: markerBefore(previous, e) });
      previous = e;
    }
    while (h < results.between.length) out.push({ k: 'result', result: results.between[h++] });
    while (r < recs.length) out.push({ k: 'rec', r: recs[r++] });
    // r18-live (Sam's 09): working, and no reply under her last message yet (its entry not come): the start line all
    // the same, so the turn reads alive from the moment she sends.
    // A steer appears after the reply already in progress. It doesn't start a
    // second reply, so adding a second 'Starting' line here moves the whole view.
    const newest = v.entries.findLast(e => e.type === 'user' || e.type === 'agent');
    if (s?.run === 'working' && newest?.type !== 'agent' && !(newest?.type === 'user' && newest.steered && v.lastAgent?.state === 'working')) out.push({ k: 'start' });
    out.push({ k: 'tail' });
    for (const q of v.queue) out.push({ k: 'q', q });
    // REMOTE.md (round 9): what waits in the outbox for this thread, where it will be.
    for (const w of waiting) out.push({ k: 'w', w });
    return out;
  });
  const lastAgentId = $derived(v?.lastAgent?.id);
  const pending = $derived(v?.pending[0]);
  const answered = $derived(app.answers.get(id));
  // Round 26 (item 11): while an answer to the request waits in the outbox, its keys are not drawn again (a second
  // visit showed them, and Sam's picture got two Allows); its receipt line says it waits.
  const held = $derived(pending?.type === 'request' && answersWaiting(app.away, id).some((w) => answerId(w) === pending.id));
  const kind = $derived(s?.attention.kind);
  // The change belongs to the thread. Place it in the last answer's header only when
  // that answer is still at the end. Notices, empty threads and history pages use the tail.
  const review = $derived(kind === 'review' && s?.run !== 'working' && v?.lastAgent?.state !== 'working' && !s?.done && !pending ? s?.change : undefined);
  const reviewOwner = $derived.by(() => {
    if (!review) return;
    const last = items[items.findIndex(x => x.k === 'tail') - 1];
    if (last?.k === 'e' && last.e.type === 'agent' && last.e.state === 'done') return last.e.id;
  });
  const failed = $derived(v?.lastAgent?.state === 'failed' ? v.lastAgent : undefined);
  let PlanCard = $state.raw<Component<{ id: string; pd: RequestPending; compact?: boolean }> | null>(null);
  $effect(() => {
    if (pending?.type === 'request' && pending.tool === 'plan' && !PlanCard) void import('./cards/PlanCard.svelte').then((m) => (PlanCard = m.default));
  });
  /** The restore a "restored" notice speaks of, by the id it carries. */
  function restoreOf(e: NoticeEntry) {
    if (!v || (e.notice !== 'restored' && e.notice !== 'reverted') || !e.restoreId) return undefined;
    return v.restores.find((r) => r.id === e.restoreId);
  }

  let scroller: HTMLDivElement | undefined = $state();
  let api: VListApi | undefined = $state();
  let placed = false;
  $effect(() => {
    const owner = v;
    if (!owner) return;
    const capture = () => {
      if (following || !scroller || !placed) return;
      const { top, bottom } = scroller.getBoundingClientRect();
      // Prefer the first line of a message over a fragment of its predecessor
      // whose wrapping changes at the new width. Keep a tall reply as fallback.
      for (const row of scroller.querySelectorAll<HTMLElement>('.vl > .vi[data-vk]')) {
        const box = row.getBoundingClientRect();
        if (box.bottom <= top || box.top >= bottom || box.height <= 1) continue;
        owner.layoutPlace = { key: row.dataset.vk!, top: box.top - top, start: scroller.scrollTop <= 1 };
        if (box.top >= top - 1) break;
      }
    };
    owner.captureLayoutPlace = capture;
    return () => {
      if (owner.captureLayoutPlace === capture) owner.captureLayoutPlace = undefined;
    };
  });
  $effect(() => {
    if (v?.loaded && api && !placed) {
      placed = true;
      const place = v.layoutPlace;
      v.layoutPlace = undefined;
      // Opened at its end: whatever an earlier visit left of "scrolled up" is gone.
      if (view.away === id) view.away = null;
      void tick().then(() => {
        // A search that found an entry: to it. Otherwise to the end.
        const f = wk.found;
        const k = f ? items.findIndex((x) => x.k === 'e' && x.e.id === f) : -1;
        if (!f && place && api?.restoreRow(place.key, place.top, place.start)) return;
        if (k >= 0) {
          api?.reveal(k);
          requestAnimationFrame(() => api?.reveal(k));
        } else {
          if (f) void findOlder(f);
          api?.toEnd();
          requestAnimationFrame(() => api?.toEnd());
        }
      });
    }
  });
  /** A found entry older than what is loaded: search up to 5,000 earlier entries, even with small linked pages. */
  async function findOlder(f: string) {
    const start = v?.entries.length ?? 0;
    while (v?.more && v.entries.length - start < 5000 && wk.found === f) {
      const oldest = v.entries[0]?.id;
      await v.loadOlder();
      await tick();
      if (!v || v.closed || v.entries[0]?.id === oldest || wk.found !== f) return;
      const k = items.findIndex((x) => x.k === 'e' && x.e.id === f);
      if (k >= 0) {
        requestAnimationFrame(() => api?.reveal(k));
        return;
      }
    }
  }
  // A reply can point to a paragraph in a long, windowed message or a helper
  // displayed independently of the turn that launched it. Never navigate another view.
  $effect(() => {
    const owner = v;
    if (!owner) return;
    let ticket = 0;
    owner.composer.revealReply = async quote => {
      const current = ++ticket;
      const active = () => current === ticket && owner === app.detail && !!scroller;
      const index = () => items.findIndex(x => x.k === 'result' ? x.result.key === quote.id :
        x.k === 'e' && (x.e.id === quote.id || results.byReply.get(x.e.id)?.some(r => r.key === quote.id)));
      const start = owner.entries.length;
      while (active() && index() < 0 && owner.more && owner.entries.length - start < 5000 && !app.away?.offline) {
        const before = owner.entries[0];
        await owner.loadOlder();
        await tick();
        if (before === owner.entries[0]) break;
      }
      if (!active()) return;
      const k = index();
      if (k < 0) return app.say('The original message is unavailable.');
      api?.reveal(k);
      await tick();
      requestAnimationFrame(() => {
        if (!active()) return;
        const attr = quote.id.startsWith('result:') ? 'data-helper-result' : 'data-cx';
        const value = attr === 'data-cx' ? 'm:' + quote.id : quote.id;
        const row = scroller?.querySelector<HTMLElement>('[' + attr + '="' + CSS.escape(value) + '"]');
        if (!row) return;
        const part = quotedPart(row, quote.excerpt) ?? row;
        part.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' });
        if (effects.moves) part.animate?.([
          { backgroundColor: 'color-mix(in srgb, var(--color-acc) 22%, transparent)' },
          { backgroundColor: getComputedStyle(part).backgroundColor }
        ], { duration: 800, easing: 'ease-out' });
      });
    };
    return () => { ticket++; owner.composer.revealReply = undefined; };
  });
  function loadNearTop() {
    if (placed && v?.more && !v.older && !v.olderFailed && !app.away?.offline) void v.loadOlder();
  }
  // A short page may give us no scrollbar. Check after measurement, on resize and after each page.
  // Never keep fetching after a failed read. The button remains available for an explicit retry.
  $effect(() => {
    const el = scroller;
    if (!el || !api || !v?.loaded || !v.more || v.older || v.olderFailed || app.away?.offline) return;
    let frame = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        if (el.clientHeight && el.scrollHeight <= el.clientHeight + 1) loadNearTop();
      });
    });
    observer.observe(el);
    if (inner) observer.observe(inner);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
    };
  });
  // A fast upward flick needs more lead time than a slow read. Never treat
  // a prepend's downward anchor correction as a request for another page.
  let lastTop = 0, lastScrollAt = 0;
  function onScroll() {
    if (scroller) {
      const { scrollTop, clientHeight, scrollHeight } = scroller;
      const now = performance.now();
      const up = lastTop - scrollTop;
      const speed = up / Math.max(16, now - lastScrollAt);
      lastTop = scrollTop;
      lastScrollAt = now;
      if ((up > 0 || scrollTop <= 1) && clientHeight && scrollHeight - scrollTop - clientHeight > 1 &&
          scrollTop <= Math.min(4 * clientHeight, 1.5 * clientHeight + speed * 220)) loadNearTop();
      measureEnd(scroller);
      const away = placed && awayFromEnd;
      if (away && view.away !== id) view.away = id;
      else if (!away && view.away === id) view.away = null;
    }
  }
  $effect(() => {
    const mine = () => {
      api?.toEnd();
      if (view.away === id) view.away = null;
    };
    view.toEnd = mine;
    return () => {
      // No state is written as the conversation goes (written then, it left the detail column on its old page when a
      // fork opened a new thread, and woke a closing phone page's keys); `toEnd` is a plain field.
      if (view.toEnd === mine) view.toEnd = null;
    };
  });
  // Find in a thread (newthread/FindBar.svelte) brings the entry it found into view.
  $effect(() => {
    const reveal = (eid: string) => {
      const k = items.findIndex((x) => x.k === 'e' && x.e.id === eid);
      if (k >= 0) api?.reveal(k);
      return k >= 0;
    };
    findView.reveal = reveal;
    return () => {
      if (findView.reveal === reveal) findView.reveal = null;
    };
  });
  // Follow new outgoing messages. During an active reply, respect a deliberate
  // scroll up through earlier messages, even when a queued row becomes a send.
  // Animate only newly received content. The virtual list owns all row
  // positions, so these effects stay inside its measurement boxes.
  let seen: Set<string> | null = null;
  let queued = new Set<string>();
  let offlineKeys: Set<string> | null = null;
  let catchingUp = false;
  let caughtUp = $state(false);
  let clearOnline: ReturnType<typeof setTimeout> | undefined;
  let lostAt: number | undefined;
  $effect(() => {
    const here = v;
    const offline = app.status !== 'open' || app.machine(s?.machineId)?.online === false;
    const revision = here?.refreshed;
    if (offline) {
      offlineKeys ??= seen;
      caughtUp = false;
    } else if (here && revision && offlineKeys && revision !== lostAt) {
      const prior = offlineKeys;
      offlineKeys = null;
      catchingUp = true;
      caughtUp = true;
      clearTimeout(clearOnline);
      clearOnline = setTimeout(() => caughtUp = false, 2200);
      void tick().then(() => {
        catchingUp = false;
        if (here !== v || !scroller || !effects.moves) return;
        let order = 0;
        for (const row of scroller.querySelectorAll<HTMLElement>('.vl > .vi[data-vk]')) {
          if (prior.has(row.dataset.vk!)) continue;
          const body = row.querySelector<HTMLElement>('.agw,.msg');
          if (body) body.animate?.([{opacity: 0}, {opacity: 1}], {duration: 200, delay: Math.min(order++, 4) * 80, fill: 'backwards'});
        }
      });
    }
    if (offline) lostAt = revision;
  });
  $effect(() => {
    const rows = items.map((x) => ({ k: x.k, key: key(x), mine: (x.k === 'e' && x.e.type === 'user') || x.k === 'q' || x.k === 'w' }));
    untrack(() => {
      const before = seen;
      const previousQueue = queued;
      queued = new Set(rows.filter(r => r.k === 'q').map(r => r.key));
      const sent = placed && sentNow(before, rows);
      seen = v?.loaded ? new Set(rows.map((r) => r.key)) : null;
      // Incoming messages from another client during recovery aren't local sends.
      if (!sent || catchingUp) return;
      // Respect the reader on every send, including an idle turn, outbox replacement
      // and a queued message that the engine commits as an ordinary user row.
      const outgoing = rows.findLast(r => r.mine && !before?.has(r.key));
      const fromQueue = outgoing?.k === 'e' && [...previousQueue].some(k => !queued.has(k));
      void tick().then(() => {
        api?.glideEnd(true);
        if (!scroller || !outgoing || !following || !effects.moves || offlineKeys) return;
        const body = scroller.querySelector<HTMLElement>(`.vi[data-vk="${CSS.escape(outgoing.key)}"] .msg.me`);
        if (!body) return;
        const fade = document.documentElement.dataset.lookMotion === 'dissolve';
        body.animate?.([
          { opacity: 0, transform: fade ? 'none' : fromQueue ? 'translate(-16px, 8px)' : 'translateY(8px) scale(.98)' },
          { opacity: 1, transform: 'none' },
        ], { duration: 260, easing: 'cubic-bezier(.23,1,.32,1)' });
      });
    });
  });
  // Round 27 (Sam's 61, "sending a message sent the chat up", and every send): the list is told the moment she sends,
  // before her message arrives, so the room the box leaves as it shrinks back is held for her message to glide into;
  // at no other time is room held (ui/follow.ts mayHoldRoom). Her message box is this conversation's when the nearest
  // element holding both holds no other conversation (side by side, each pane has its own).
  function ours(t: Element | null): boolean {
    if (!t || !scroller) return false;
    if (scroller.contains(t)) return true;
    const box = t.closest('.comp');
    if (!box) return false;
    let a: Element | null = scroller.parentElement;
    while (a && !a.contains(box)) a = a.parentElement;
    return !!a && a !== document.body && a.querySelectorAll('.conv').length === 1;
  }
  $effect(() => {
    const el = scroller;
    if (!el) return;
    const on = (e: Event) => {
      const t = e.target as Element | null;
      if (e.type === 'lumen-live-send' || (e.type === 'click' && t?.closest('.qnow'))) {
        if (ours(t)) api?.sending(true);
        return;
      }
      const ke = e as KeyboardEvent;
      const ta = t instanceof HTMLTextAreaElement ? t : null;
      const send = e.type !== 'keydown' && !!t?.closest?.('.comp .send:not([aria-disabled="true"]), .qnow');
      if (isSendKey({ type: e.type, key: ke.key, shiftKey: ke.shiftKey, isComposing: ke.isComposing, filled: !!ta?.closest('.comp') && !!ta.value.trim(), send }) && ours(t)) api?.sending();
    };
    // Round 27 (Sam's 87): after the message box has handled a key, a paste or a press (and so grown or shrunk,
    // Composer.svelte grow()), the list stands at its end again before the frame is drawn (VList stay()).
    const after = (e: Event) => {
      const t = e.target as Element | null;
      if (t?.closest?.('.comp') && ours(t)) queueMicrotask(() => api?.stay());
    };
    const AFTER = ['input', 'keydown', 'paste', 'cut', 'click', 'compositionend'] as const;
    document.addEventListener('lumen-live-send', on, true);
    document.addEventListener('keydown', on, true);
    document.addEventListener('pointerdown', on, true);
    document.addEventListener('click', on, true);
    for (const k of AFTER) document.addEventListener(k, after);
    return () => {
      document.removeEventListener('lumen-live-send', on, true);
      document.removeEventListener('keydown', on, true);
      document.removeEventListener('pointerdown', on, true);
      document.removeEventListener('click', on, true);
      for (const k of AFTER) document.removeEventListener(k, after);
    };
  });
  // The jump control belongs to this list, but is laid out with this pane's
  // composer so the keyboard, notices and composer resizes move them together.
  onMount(() => {
    dock = jumpDock;
    return () => { if (dock === jumpDock) dock = undefined; };
  });
  // At the foot of a queue the jump button would sit on Send now. Use the
  // existing 60 px "away" threshold until the last row clears the composer.
  let awayFromEnd = $state(false);
  // Each pane owns its bar. Keep a dead band wider than the height change so
  // a resize caused by the bar cannot repeatedly expand and collapse it.
  let reading = false;
  function measureEnd(el: HTMLElement) {
    const distance = el.scrollHeight - el.scrollTop - el.clientHeight;
    awayFromEnd = distance > 60;
    // A send can move the bottom away while the list glides to it. Switching
    // headers mid-glide moves the transcript even though nobody scrolled up.
    const next = placed && !following && readingHeader(distance, reading);
    if (reading !== next) {
      reading = next;
      onreading?.(reading);
    }
  }
  let following = $state(true);
  let leftAt = 0;
  let newBelow = $state(false);
  let leftId = $state<string>();
  const unseen = $derived.by(() => {
    if (!newBelow || !leftId || !v) return 0;
    const rows = v.entries;
    let count=0;
    for (let i=rows.length-1; i>=0; i--) {
      if (rows[i].id === leftId) return count;
      if (rows[i].type === 'agent' || rows[i].type === 'user') count++;
    }
    return 0;
  });
  function onfollow(f: boolean) {
    if (f && reading) {
      reading = false;
      onreading?.(false);
    }
    if (following && !f) leftId = v?.entries.at(-1)?.id;
    if (f) leftId = undefined;
    following = f;
    if (!f && scroller) measureEnd(scroller);
    newBelow = !f && !!scroller && scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight > 2;
    leftAt = f ? 0 : (scroller?.scrollHeight ?? 0);
  }
  let inner: HTMLDivElement | undefined = $state();
  // VList anchors the pressed fold. Only a scroll or the jump tab should reattach
  // a reader who is inspecting it, even if the reply is still streaming.
  $effect(() => {
    const el = inner;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => {
      if (!following && scroller) {
        measureEnd(scroller);
        if (!newBelow && scroller.scrollHeight > leftAt + 8) newBelow = true;
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  });
  const showJump = $derived(newBelow && !following && (!v?.queue.length || awayFromEnd));
  const writing = $derived(showJump && s?.run === 'working' && !s.compacting && !s.waitingOn && !s.quietSince &&
    v?.lastAgent?.state === 'working' && !!v.lastAgent.text && !v.lastAgent.steps.some(step => step.state === 'running'));
  // When the tab appears, keep the end of a
  // visible table or figure in view. Never snap during subsequent scrolling,
  // streaming updates or changes to the tab's label.
  function clearDock(tab: HTMLElement) {
    // boxRoom and VList measure the composer and new rows in ResizeObserver.
    // Read the resulting scrollport, independent of the tab's entry animation.
    let frame = requestAnimationFrame(() => { frame = requestAnimationFrame(reveal); });
    function reveal() {
      const c = scroller;
      if (!c || following || !tab.isConnected) return;
      const viewport = c.getBoundingClientRect();
      // Allow a final line just below the old edge. Larger figures and
      // content already outside the viewport stay under manual scroll control.
      const gap = 16;
      const limit = viewport.bottom + 16;
      // Leave room for the stop button when an idle composer starts a turn.
      const edge = Math.min(viewport.bottom, tab.parentElement!.getBoundingClientRect().top) - tab.offsetHeight - gap;
      for (const card of c.querySelectorAll('.mdt, .vc:not(.vc-full)')) {
        if (card.parentElement?.closest('.vc')) continue;
        const rect = card.getBoundingClientRect();
        if (rect.height > edge - viewport.top || rect.top >= edge ||
            rect.bottom <= edge || rect.bottom > limit) continue;
        const shift = Math.ceil(rect.bottom - edge);
        if (c.scrollHeight - c.clientHeight - c.scrollTop > shift + 60) c.scrollTop += shift;
        break;
      }
    }
    return { destroy: () => cancelAnimationFrame(frame) };
  }
  function goNewest() {
    newBelow = false;
    if (view.away === id) view.away = null;
    // Round 25: the same short move to the end as a send.
    if (api) api.glideEnd();
    else view.toEnd?.();
  }
  // The agent began writing while this thread is on screen (55): its word and the head's label fade in, once.
  // svelte-ignore state_referenced_locally
  let wasWorking = s?.run === 'working';
  let began = $state(false);
  let beganT: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const w = s?.run === 'working';
    untrack(() => {
      if (w && !wasWorking && v?.loaded) {
        began = true;
        clearTimeout(beganT);
        beganT = setTimeout(() => (began = false), 600);
      }
      wasWorking = w;
    });
  });
  $effect(() => {
    const el = scroller;
    if (!el) return;
    el.addEventListener('scroll', onScroll, { passive: true });
    return () => el.removeEventListener('scroll', onScroll);
  });
  const estimate = (x: Item) => (x.k === 'e' ? (x.marker ? 36 : 0) + (x.e.type === 'user' ? 60 : x.e.type === 'notice' ? 36 : x.e.type === 'exchanges' ? 60 + 56 * x.e.rows.length : 140) : x.k === 'result' ? 90 : x.k === 'q' ? 70 : x.k === 'more' || x.k === 'from' ? 48 : x.k === 'head' ? 86 : x.k === 'rec' ? 120 : 10);
  const key = (x: Item) => (x.k === 'e' ? x.e.id : x.k === 'result' ? x.result.key : x.k === 'q' ? 'q' + x.q.id : x.k === 'w' ? 'w' + x.w.sid : x.k === 'rec' ? 'r' + x.r.pd.id : x.k);
  onMount(() => {
    const initial = wk.found;
    const source = v;
    return () => {
      placed = false;
      onreading?.(false);
      // Opening a linked reply sets the destination entry before this view unmounts.
      if (wk.found === initial || source?.entries.some(e => e.id === wk.found)) wk.found = null;
      clearTimeout(beganT);
      clearTimeout(clearOnline);
    };
  });
  const noticeText = (e: Entry) => (e.type === 'notice' ? W.notice(e.notice, { agent: app.agentName(e.agentId ?? s?.agentId), access: e.access ? accessName(e.access) : undefined, detail: e.addon ? `${e.addon.name} (add-on): ${e.addon.text}` : e.detail, applies: e.applies }) : '');
  const touch = $derived(app.layout !== 'computer');
  // A message's bar of keys (POLISH.md 41) is made only for the message the pointer or the keyboard is on (the last
  // one stays, unseen, so a menu it opened keeps its key): a 5,000-entry thread keeps its nodes. On a computer each
  // message is a stop for Tab, so the keyboard reaches its keys.
  let hov = $state<string | null>(null);
  // Round 18 (lane thread; Sam: "clicking on a message inside a thread is annoying because it brings its options
  // out"): a click or a tap on a message does only what it would in a document. On a phone and a Fold a finger held on
  // it opens its keys as Lumen's menu (context/press.ts), and with a keyboard the Menu key or Shift F10 does, so each
  // message is a stop for Tab there too.
  // Read aloud is in that menu where this device has a voice: known before a finger first holds a reply (the key that
  // asked it was in the row that is gone).
  $effect(() => {
    if (touch && lastAgentId) void import('../voice/voice.svelte').then((m) => m.voice.load());
  });
  const engage = (eid: string, label: string) =>
    touch
      ? { role: 'article', tabindex: 0, 'aria-label': label, 'aria-description': WC.holdForKeys, 'aria-keyshortcuts': 'Shift+F10' }
      : { role: 'article', tabindex: 0, 'aria-label': label, onpointerenter: () => (hov = eid), onfocusin: () => (hov = eid) };
</script>

{#snippet jumpDock()}
  {#if showJump}
    {@const label = unseen ? WR24.newMessages(unseen) : writing ? WC.isWriting(name) : WR24.toEnd}
    <div class="nbw">
      <button class="nbk k" use:clearDock aria-label={label === WR24.toEnd ? label : label + ', ' + WR24.toEnd} onclick={goNewest}>
        <Icon name="arrow-down" size={15} />
        <span class="nbt" aria-live="polite" aria-atomic="true">
          {#if unseen}{#key unseen}<b class="count39">{label}</b>{/key}{:else}{label}{/if}
        </span>
        {#if writing && !unseen}<span class="jump-dots" aria-hidden="true"><i></i><i></i><i></i></span>{/if}
      </button>
    </div>
  {/if}
{/snippet}

<div class="db conv" class:docked={showJump} class:loaded39={v?.loaded && v?.more} bind:this={scroller} use:swipeReply={app}>
  <div class="in" bind:this={inner}>
    {#if v?.loaded}
      <VList {items} {key} {estimate} {scroller} {row} follow anchor leadingKey="more" bind:api label={W.thread} {onfollow} />
    {:else if v?.error}
      <div class="note" role="status">
        {WW.loadFailed}
        <button class="lk k" onclick={() => app.showSelected(true)}>{W.retry}</button>
      </div>
    {:else}
      <div class="note" role="status" aria-busy="true">{WW.loadingThread}</div>
    {/if}
  </div>
</div>
{#if caughtUp}
  <div class="caught-up" role="status"><Icon name="wifi" size={15} />Back online</div>
{/if}
{#if wk.viewing}<PictureView />{/if}
<RecordKeeper {id} />
<VoiceSlot part="reader" {id} />

<!-- Round 16 (recover): each row in a boundary of its own, so one message that can't be drawn says so in its place and
     the rest of the thread goes on (VList draws only the rows in view). -->
{#snippet row(x: Item)}
  <Recover name={x.k === 'e' ? 'A message' : 'A part of the thread'} small>{@render rowOf(x)}</Recover>
{/snippet}
{#snippet rowOf(x: Item)}
  {#if x.k === 'e'}
    {#if x.marker}<TimelineBreak marker={x.marker} />{/if}
    {#if x.e.type === 'user'}
      <div class="msg me" data-cx="m:{x.e.id}" class:found={wk.found === x.e.id} {...engage(x.e.id, WC.yours)}>
        <MessageBody text={x.e.text} mentions={x.e.mentions} threadId={id} files={x.e.attachments} />
        {#if x.e.steered}<SteeredMark at={x.e.steered} unread={!!x.e.unread} agent={app.agentName(s?.agentId)} />{/if}
        <MsgKeys {id} e={x.e} engaged={hov === x.e.id} />
      </div>
    {:else if x.e.type === 'exchanges'}
      <AgentQuestions owner={id} rows={x.e.rows} />
    {:else if x.e.type === 'notice' && x.e.notice === 'comment'}
      <!-- r17-terms: a comment (a guest's, or her own note), loaded when a thread first has one. -->
      {#await import('../terms/CommentLine.svelte') then m}<m.default e={x.e} {id} />{/await}
    {:else if x.e.type === 'notice' && x.e.bot}
      <BotNoteLine e={x.e} owner={id} replies={asides.replies.get(x.e.id)} />
    {:else if x.e.type === 'notice' && x.e.notice === 'helpers-told'}<div class="note">{#await import('../wake/HelpersToldLine.svelte') then M}<M.default e={x.e} agentId={s?.agentId} />{/await}</div>
    {:else if x.e.type === 'notice' && x.e.notice === 'turn-undone'}
      {#await import('../undo/TurnUndone.svelte') then M}<M.default {id} e={x.e} />{/await}
    {:else if x.e.type === 'notice' && isCompaction(x.e)}
      <ContextMarker {id} e={x.e} entries={v?.entries} />
    {:else if x.e.type === 'notice'}
      {@const r = restoreOf(x.e)}
      <div class="note" data-thread={id} data-confirmation={x.e.notice === 'merged' ? 'merge' : undefined}>
        <NoticeLine e={x.e} text={noticeText(x.e)} agentId={s?.agentId} />
        {#if r && !r.undone && app.has('checkpoints')}{' '}<button class="lk k" onclick={() => undoRestore(app, id, r.id)}>{x.e.notice === 'reverted' ? W.undo : WW.undoUndo}</button>{/if}
        {#if x.e.notice === 'engine-restarted' && v?.entries.at(-1)?.id === x.e.id && s?.run !== 'working' && s?.run !== 'waiting'}{' '}<button class="lk k" data-tip={WK.resumeTip} onclick={() => app.send(id, WK.resumeText)}>{WK.resume}</button>{/if}
      </div>
    {:else}
      {@const entryId = x.e.id}
      <div class="agw" data-cx="m:{x.e.id}" class:found={wk.found === x.e.id} {...x.e.state !== 'working' ? engage(x.e.id, WC.reply(app.agentName(x.e.agentId))) : {}}>
        <AgentMsg e={x.e} approvals={approved.groups.get(x.e.id)} entries={v?.entries} review={x.e.id === reviewOwner ? review : undefined} results={results.byReply.get(x.e.id)} receipts={receipts.byReply.get(x.e.id)} compacting={s?.compacting} live={x.e.id === lastAgentId && x.e.state === 'working' && s?.run === 'working'} offers={s?.memoryGiven !== undefined} {began} />
        <!-- r27-computer (76): what the agent does on the computer, live, under the thread's last reply. -->
        {#each appCards.filter(c => c.entryId === entryId) as card (card.id)}
          {#await import('../tools/McpApp.svelte') then m}<m.default {card} threadId={id} />{/await}
        {/each}
        {#if x.e.id === lastAgentId && app.has('computer-use')}<ComputerLive threadId={id} />{/if}
        {#if x.e.offers?.length && x.e.state !== 'working'}<Offers {id} e={x.e} />{/if}
        {#if x.e.state !== 'working'}<Opinions {id} entryId={x.e.id} />{/if}
        {#if x.e.state !== 'working'}<MsgKeys {id} e={x.e} last={x.e.id === lastAgentId} engaged={hov === x.e.id} />{/if}
      </div>
    {/if}
  {:else if x.k === 'result'}
    <div class="msg ag"><HelperReport result={x.result} /></div>
  {:else if x.k === 'head'}
    <ThreadHead {id} {began} />
  {:else if x.k === 'rec'}
    <ReqRecord {id} r={x.r} />
  {:else if x.k === 'more'}
    <div class="note"><button class="lk k" aria-busy={v?.older} onclick={() => v?.loadOlder()}>{v?.older ? WW.loadingEarlier : v?.olderFailed ? W.retry : WW.earlier}</button></div>
  {:else if x.k === 'from' && s?.undoneAt}
    {#await import('../undo/UndoneFrom.svelte') then M}<M.default {id} />{/await}
  {:else if x.k === 'from'}
    <div class="note">
      {WW.forkedFrom}{' '}
      {#if parent}<button class="lk k bidi" onclick={() => s?.forkedFrom && (app.phone ? app.pushPage(s.forkedFrom.threadId, 'thread') : app.select(s.forkedFrom.threadId, 'thread'))}>{parent.title || W.untitled}</button>{:else}{W.untitled}{/if}
    </div>
  {:else if x.k === 'start'}
    <div class="msg stl-solo"><StartLine model={s?.model} compacting={s?.compacting} agentId={s?.agentId} at={s?.attention.startedAt ?? s?.attention.at} /></div>
  {:else if x.k === 'q'}
    <Queued {id} q={x.q} />
  {:else if x.k === 'w'}
    <!-- REMOTE.md (round 9): loaded only when something waits, so the first page carries none of it. -->
    {#await import('../offline/Waiting.svelte') then M}<M.default w={x.w} />{/await}
  {:else if review}
    <!-- The key gives back 12 px above and below its 44 px tap (thread/ReviewChanges.svelte); this row pays it. -->
    {#if !reviewOwner}<div class="rvt"><ReviewChanges {id} change={review} /></div>{/if}
  {:else if pc}
    <AskTail {id} />
  {:else}
    {#if pending?.type === 'request' && pending.tool === 'plan' && !answered && !held}
      {#if PlanCard}<PlanCard {id} pd={pending} compact />{/if}
    {:else if pending?.type === 'request' && !answered && !held}
      <!-- Round 14 (lane r14-phone, Sam's 14): a phone's and a Fold's request in the computer's minimal look; the
           message box is its "what to do instead" (screens/thread/answer-box.ts). -->
      {#key pending.id}<ReqBlock {id} pd={pending} />{/key}
    {:else if (pending as { type: string } | undefined)?.type === 'addon'}{#await import('../addons-manage/InstallCard.svelte') then M}<M.default {id} pd={pending as never} phone />{/await}
    {:else if pending?.type === 'secret' && !answered}
      <div class="askc t-amber"><SecretCard {id} pd={pending} compact phone={app.phone} /></div>
    {:else if pending?.type === 'question' && isCard(pending) && !answered}
      <div class="askc t-blue">
        <div class="ah"><Icon name="message-square" size={15} class="blue" /><b>{WK.questions(name, 1 + (pending.more?.length ?? 0))}</b></div>
        <QuestionCard {id} pd={pending} compact />
      </div>
    {:else if pending?.type === 'question' && !answered}
      <!-- Round 14 (25): as on a computer, each choice a key of its own and the message box her own words. -->
      <div class="r10ask r10card pq14">
        <div class="r10lab"><Icon name="message-square" size={15} class="r10blu" /><span class="bidi">{WK.questions(name, 1)}</span></div>
        {#key pending.id}<QuestionAsk {id} pd={pending} />{/key}
      </div>
    {:else if kind === 'failure' && !answered && s?.run === 'failed' && failed?.failureKind === 'limit'}
      <!-- Round 28 (item 100 B): the limit is a row of the one card above the message box (endcard/EndCard.svelte). -->
    {:else if kind === 'failure' && !answered && s?.run === 'failed' && failed?.failureKind}
      <div class="askc fixa {failed.failureKind === 'offline' || failed.failureKind === 'limit' ? 't-amber' : 't-red'}">
        <FailFix e={failed} compact />
        <FixKeys {id} e={failed} compact />
        <FailureDetails e={failed} />
      </div>
    {:else if kind === 'failure' && !answered && s?.run === 'failed'}
      <div class="askc t-red">
        <div class="ah"><Icon name="circle-x" size={15} class="bad" /><b>{s.attention.detail ?? failed?.failure?.message ?? W.failedCard}</b></div>
        <div class="keys"><button class="btn pri k" onclick={() => app.retry(id)}><Icon name="refresh-cw" size={14} />{W.retry}</button></div>
        <FailureDetails e={failed} cause={s.attention.detail ?? failed?.failure?.message} />
      </div>
    {:else if answered && answered.kind !== 'request'}
      <After {id} inThread />
    {/if}
  {/if}
{/snippet}

<style>
  .rvt { display: flex; padding: 12px 0 18px; }
  /* The jump tab alone floats over the thread. Its empty side remains
     visible, scrollable and clickable all the way down to the composer. */
  .nbw {
    position: relative;
    z-index: 1;
    height: 0;
    pointer-events: none;
  }
  :global(.ph) .nbk { inset-inline-end: 26px; }
  .nbk {
    position: absolute;
    bottom: 0;
    inset-inline-end: calc(26px + max(0px, 50% - 320px));
    display: flex;
    width: fit-content;
    align-items: center;
    gap: 7px;
    max-width: min(602px, 100% - 38px);
    min-width: 0;
    min-height: 32px;
    padding: 0 14px;
    font: 620 13px/1.25 var(--font-sans);
    color: var(--color-acc-tx);
    background: color-mix(in srgb, var(--color-acc) 10%, var(--color-raise));
    border: 1px solid color-mix(in srgb, var(--color-acc) 24%, var(--color-raise));
    border-bottom: none;
    border-radius: var(--radius-16) var(--radius-16) 0 0;
    pointer-events: auto;
  }
  .nbk:is(:hover,:focus-visible) {
    background: color-mix(in srgb, var(--color-acc) 17%, var(--color-raise));
  }
  .nbt, .count39 {
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .count39 { display: block; font-weight: inherit; }
  .nbk :global(.ic), .jump-dots { flex: none; }
  .jump-dots { display: flex; gap: 2px; }
  .jump-dots i { width: 3px; height: 3px; background: currentColor; border-radius: 50%; }
  @media (prefers-reduced-motion: no-preference) {
    :global(:root:not([data-effects=off]):not([data-look-motion=dissolve])) .jump-dots i {
      animation: writing-dot 1.3s ease-in-out var(--delay, 0ms) infinite;
    }
    .jump-dots i:nth-child(2) { --delay: 150ms; }
    .jump-dots i:nth-child(3) { --delay: 300ms; }
  }
  @keyframes writing-dot {
    0%, 60%, 100% { opacity: .55; }
    30% { opacity: 1; transform: translateY(-2px); }
  }
  @media (pointer: coarse) {
    .nbk { min-height: 44px; font-size: 13.5px; }
  }
</style>
