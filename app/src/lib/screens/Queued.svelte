<script lang="ts">
  // A queued message (round 9, p10): it keeps its place in the conversation, with one line under it: what it waits
  // for, one key (Send now, where the agent can be told now), and a "more" key for the rest: Edit, Send later or Send
  // when the agent is free, Move up and Move down (THREAD-39, feature `queue-order`), Remove. On a computer "more" is
  // a menu; on a phone and the Fold it is a sheet. Both keys are 30 px drawings in 44 px hit boxes on touch.
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import type { QueuedMessage, ThreadShell } from '../protocol/types';
  import Attached from './Attached.svelte';
  import { splitReply, withReply } from '../state/inline-reply';
  import MessageBody from './MessageBody.svelte';
  import LaterDialog from './LaterDialog.svelte';
  import ThreadArt from '../ui/ThreadArt.svelte';
  import '../ui/thread-note.css';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import PSheet from './compose/PSheet.svelte';
  import { requeue, sendNow } from '../state/work.svelte';
  import { W } from '../words';
  import { WW, when } from '../words-work';
  import { WT9 } from './compose/words-turn';
  import { WOC } from '../words-opencode';

  // Round 26 (Sam's 20): a side thread's queue (screens/side/SideConvo.svelte) passes its own shell and queue, since
  // a side thread is in no list and is not the thread on screen.
  let { id, q, shell, queue }: { id: string; q: QueuedMessage; shell?: ThreadShell; queue?: QueuedMessage[] } = $props();
  const app = useApp();
  const s = $derived(shell ?? app.shells.get(id));
  // Send Later's time (PROTOCOL-2.md): sendAt. A queued message's at is when it was queued.
  const sendAt = $derived(q.sendAt);
  const later = $derived(sendAt !== undefined && sendAt > app.now);
  const list = $derived(queue ?? (app.detail?.id === id ? app.detail.queue : []));
  const at = $derived(list.findIndex((x) => x.id === q.id));
  const order = $derived(app.has('queue-order') && list.length > 1);
  const canLater = $derived(app.has('send-later'));
  const busy = $derived(s?.run === 'working' || s?.run === 'waiting');
  // r16-opencode: the key is the thread's agent's to say: Send now where it can be told while it works, Stop and
  // send where it can't (it stops the reply and sends this at once). Never by the engine's feature alone.
  const agentName = $derived(app.agentName(s?.agentId));
  const tells = $derived(!!app.agent(s?.agentId)?.can?.includes('steer'));
  // r27-steer (Sam's 97): with `steer-all` every agent is steered (its reply ended quietly and carried on with these
  // words where it can't be told mid-way): Send now everywhere, never Stop and send.
  const stopFirst = $derived(busy && !tells && !app.has('steer-all'));
  // r27-steer (Sam's 90): Send now is offered only where it goes now. One that names models or projects waits for the
  // reply's end (its helpers and reads begin with a run of their own), and one with files did with an engine from
  // before `steer-files`: a key that only ever answered "Queued" did nothing she could see.
  const goesNow = $derived(!busy || app.has('steer-all') || (!q.mentions?.length && (!q.attachments?.length || app.has('steer-files'))));
  // What it waits for, in one line.
  const waits = $derived(later && sendAt ? { icon: 'calendar-clock', words: `Sends ${when(sendAt, app.minute)}` } : busy ? { icon: 'clock', words: WT9.waitsReply } : { icon: 'clock', words: WT9.waitsYou });
  let handingOff = $state(false);
  async function sendQueued(stop = false) {
    if (handingOff) return;
    handingOff = true;
    try {
      await sendNow(app, id, q.id, stop);
    } finally {
      handingOff = false;
    }
  }
  let editing = $state(false);
  let saving = $state(false);
  async function save() {
    if (saving || !text.trim()) return;
    saving = true;
    try {
      const updated = withReply(text.trim(), splitReply(q.text).reply);
      if (await requeue(app, id, q.id, { text: updated })) editing = false;
    } finally {
      saving = false;
    }
  }
  function editKey(event: KeyboardEvent) {
    if (event.isComposing || saving) return;
    if (event.key === 'Escape') editing = false;
    else if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) void save();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
  let text = $state('');
  let picking = $state(false);
  let sheet = $state(false);
  let row: HTMLElement | undefined = $state();
  const touch = $derived(app.layout !== 'computer');

  async function move(to: number) {
    try {
      await app.out('thread.requeue', { id, queuedId: q.id, to }, id);
    } catch (e) {
      app.fail(e);
    }
  }
  function edit() {
    text = splitReply(q.text).text;
    editing = true;
  }
  /** A sheet's row: the sheet closes first, then the act. */
  function act(fn: () => unknown) {
    sheet = false;
    void fn();
  }
</script>

<div class="msg me q" bind:this={row}>
  {#if editing}
    <div class="qed thread-note" role="group" aria-label={WW.editQueued}>
      <div class="edit-head note-head">
        <span class="note-art"><ThreadArt kind="edit" /></span>
        <div class="note-label">
          <strong>{WW.editQueued}</strong>
          <div class="note-meta">
            {#if order && at >= 0}
              <span class="place" title={WT9.place(at + 1, list.length)}>{at + 1}/{list.length}</span>
              <span aria-hidden="true">·</span>
            {/if}
            <span>{waits.words}</span>
          </div>
        </div>
        <div class="edit-actions note-actions">
          <div class="note-tools">
            <button class="btn pri k" disabled={saving || !text.trim()} aria-disabled={saving || !text.trim()}
              aria-keyshortcuts="Control+Enter Meta+Enter" onclick={save}>
              <Icon name="check" size={15} />{WW.saveQueued}
            </button>
          </div>
          <button class="btn note-close k cancel" disabled={saving} aria-label={W.cancel} data-tip={W.cancel} onclick={() => (editing = false)}>
            <Icon name="x" size={17} />
          </button>
        </div>
      </div>
      <div class="draft-body">
        <!-- svelte-ignore a11y_autofocus -->
        <textarea class="bidi" bind:value={text} rows="2" aria-label={WW.editQueued} autofocus
          readonly={saving} onkeydown={editKey}></textarea>
        {#if q.attachments?.length}<Attached list={q.attachments} />{/if}
      </div>
    </div>
  {:else}
    <MessageBody text={q.text} mentions={q.mentions} threadId={id} files={q.attachments} />
  {/if}
  {#if !editing}
    <div class="qline" class:handingOff data-queue={q.id} aria-label={order ? WT9.place(at + 1, list.length) : undefined} role={order ? 'group' : undefined}>
      {#if order && at >= 0}<span class="qpos" aria-hidden="true">{at + 1}/{list.length}</span>{/if}
      {#if !later && busy}
        <span class="qw ell" role="status" data-tip={waits.words}>{WT9.queued}<span class="sr">. {waits.words}</span></span>
      {:else}
        <span class="qw ell" title={waits.words}><Icon name={waits.icon} size={14} /><span class="ell">{waits.words}</span></span>
      {/if}
      {#if app.has('steer')}
        {#if stopFirst}
          <button class="qnow k" aria-label={order ? [WOC.stopAndSend, WT9.place(at + 1, list.length), q.text.slice(0, 96)].join(', ') : WOC.stopAndSend} data-tip={WOC.stopAndSendTip(agentName)} aria-busy={handingOff} onclick={() => sendQueued(true)}><Icon name="square" size={14} />{WOC.stopAndSend}</button>
        {:else if goesNow}
          <button class="qnow k" aria-label={order ? [WT9.sendNow, WT9.place(at + 1, list.length), q.text.slice(0, 96)].join(', ') : WT9.sendNow} aria-busy={handingOff} onclick={() => sendQueued()}><Icon name="send" size={14} />{WT9.sendNow}</button>
        {/if}
      {/if}
      {#if canLater}<button class="lk k direct" onclick={edit}>{WT9.edit}</button>{/if}
      <button class="lk k direct" aria-label={WT9.remove} onclick={() => app.unqueue(id, q.id)}>{W.cancel}</button>
      {#if touch}
        <button class="qmore k" aria-label={WT9.more} aria-haspopup="dialog" aria-expanded={sheet} onclick={() => (sheet = true)}><Icon name="ellipsis" size={16} /></button>
      {:else}
        <Menu label={WT9.more} tip={WT9.more} cls="qmore k" align="end">
          {#snippet button()}<Icon name="ellipsis" size={16} />{/snippet}
          {#if canLater}<DropdownMenu.Item class="pi" onSelect={edit}><Icon name="square-pen" />{WT9.edit}</DropdownMenu.Item>{/if}
          {#if canLater}
            {#if later}<DropdownMenu.Item class="pi" onSelect={() => requeue(app, id, q.id, { at: 0 })}><Icon name="clock" />{WT9.whenFree}</DropdownMenu.Item>{:else}<DropdownMenu.Item class="pi" onSelect={() => (picking = true)}><Icon name="calendar-clock" />{WT9.sendLater}</DropdownMenu.Item>{/if}
          {/if}
          {#if order}
            <DropdownMenu.Separator class="sepr" />
            <DropdownMenu.Item class="pi" disabled={at <= 0} onSelect={() => move(at - 1)}><Icon name="arrow-up" />{WT9.moveUp}</DropdownMenu.Item>
            <DropdownMenu.Item class="pi" disabled={at >= list.length - 1} onSelect={() => move(at + 1)}><Icon name="arrow-down" />{WT9.moveDown}</DropdownMenu.Item>
          {/if}
          <DropdownMenu.Separator class="sepr" />
          <DropdownMenu.Item class="pi red" onSelect={() => app.unqueue(id, q.id)}><Icon name="x" />{WT9.remove}</DropdownMenu.Item>
        </Menu>
      {/if}
    </div>
  {/if}
</div>
{#if sheet}
  <PSheet title={WT9.moreTitle} from={row} onClose={() => (sheet = false)}>
    {#if canLater}<button class="mrow k" onclick={() => act(edit)}><Icon name="square-pen" size={15} />{WT9.edit}</button>{/if}
    {#if canLater}
      {#if later}<button class="mrow k" onclick={() => act(() => requeue(app, id, q.id, { at: 0 }))}><Icon name="clock" size={15} />{WT9.whenFree}</button>{:else}<button class="mrow k" onclick={() => act(() => (picking = true))}><Icon name="calendar-clock" size={15} />{WT9.sendLater}</button>{/if}
    {/if}
    {#if order}
      <button class="mrow k" aria-disabled={at <= 0} onclick={() => at > 0 && act(() => move(at - 1))}><Icon name="arrow-up" size={15} />{WT9.moveUp}</button>
      <button class="mrow k" aria-disabled={at >= list.length - 1} onclick={() => at < list.length - 1 && act(() => move(at + 1))}><Icon name="arrow-down" size={15} />{WT9.moveDown}</button>
    {/if}
    <button class="mrow red k" onclick={() => act(() => app.unqueue(id, q.id))}><Icon name="x" size={15} />{WT9.remove}</button>
  </PSheet>
{/if}
{#if picking}
  <LaterDialog destination={s?.title || agentName} onPick={async (at) => { if (await requeue(app, id, q.id, { at })) picking = false; }} onDone={() => (picking = false)} />
{/if}

<style>
  .qed {
    width: max(82%, min(100%, 360px));
  }
  .place { flex: none; font-variant-numeric: tabular-nums; }
  .draft-body {
    background: var(--color-raise);
    padding: 12px 16px;
    border-top: 1px solid var(--color-line);
    border-end-start-radius: inherit;
    border-end-end-radius: inherit;
  }
  .draft-body:focus-within {
    border-color: color-mix(in srgb, var(--color-acc) 48%, var(--color-line));
  }
  .qed :global(.atl) {
    max-width: 100%;
    justify-content: flex-start;
  }
  .qed textarea {
    display: block;
    width: 100%;
    padding: 0;
    background: transparent;
    border: none;
    outline: none;
    resize: none;
    font: inherit;
    font-size: 13.5px;
    line-height: 1.5;
    color: inherit;
    caret-color: var(--color-acc);
    field-sizing: content;
    min-height: 2lh;
    max-height: min(8lh, 30dvh);
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  @media (pointer: coarse) {
    .qed { width: 100%; }
    .qed textarea { font-size: 16px; }
    .draft-body { padding: 10px 13px; }
  }
  .msg.q .qline { flex-wrap:wrap; }
  .msg.q .qline .qw { max-width:100%; }
  .direct { min-height:30px; }
  :global(.ph) .direct { min-height:44px; min-width:44px; }
</style>
