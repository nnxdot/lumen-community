<script lang="ts">
  const descriptionId = $props.id();
  // A message's keys: Undo this turn (round 9) on both; Undo to here (the files only), Edit and send again and Fork from here on
  // one of yours; Fork from here and Try
  // again with on a reply; Remember this and Copy on both. On a computer they are one small raised bar of icons at the
  // message's top right (POLISH.md 41), shown while the pointer is over the message or the keyboard is in it. On a
  // phone or a Fold (round 18, lane thread) a tap no longer opens a row of them under it: a finger held on the message
  // opens the same keys as Lumen's menu (context/items.ts), so there is nothing here.
  import { splitReply, withReply } from '../state/inline-reply';
  import { beginReply, replyTarget } from './thread/reply-target';
  import { replyText } from './steps/reply-text';
  import { DropdownMenu } from 'bits-ui';
  import type { AgentEntry, UserEntry } from '../protocol/types';
  import { useApp } from '../state/context';
  import { offeredOn } from '../state/machine-agents.svelte';
  import Icon from '../ui/Icon.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import Menu from '../ui/Menu.svelte';
  import Ask from './Ask.svelte';
  import Retained from './thread/Retained.svelte';
  import { editResend, fork, retryWith, undoTo } from '../state/work.svelte';
  import { WW } from '../words-work';
  import { WM } from '../words-memory';
  import { WC } from '../words-thread';
  import NoteDialog from './memory/NoteDialog.svelte';
  import { remember, rememberText } from '../state/memory.svelte';
  import UndoTurnKey from '../undo/UndoTurnKey.svelte';
  import { WUN } from '../words-undo';
  import VoiceSlot from '../voice/Slot.svelte';
  import SideKeys from './side/SideKeys.svelte';

  // engaged: the pointer or the keyboard is on this message (a computer's bar is made only then).
  let { id, e, last = false, engaged = false }: { id: string; e: UserEntry | AgentEntry; last?: boolean; engaged?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const name = $derived(app.agentName(s?.agentId));
  const working = $derived(s?.run === 'working' || s?.run === 'waiting');
  const canUndo = $derived(e.type === 'user' && !!e.checkpoint && app.has('checkpoints'));
  // Round 9 (lane undo): Undo This Turn, conversation and all; Undo to here is then drawn as the files' own key.
  const undoTurn = $derived(app.has('undo-turn'));
  const forks = $derived(app.has('forks'));
  // Round 22: only the agents the thread's computer has.
  const others = $derived(offeredOn(app, s?.machineId).filter((a) => !a.problem));
  let asking = $state<'undo' | 'edit' | null>(null);
  // Remember this (MEMORY.md): the text selected in this message when the key is pressed, or its first lines.
  const rememberable = $derived(app.has('memory') && !!app.project(s?.projectId));
  let noting = $state<string | null>(null);
  let picked = '';
  function pick(ev: PointerEvent) {
    picked = rememberText(e, (ev.currentTarget as HTMLElement).closest('.msg, .agw'));
  }
  // svelte-ignore state_referenced_locally
  let text = $state(e.type === 'user' ? e.text : '');
  const original = $derived(e.type === 'user' ? splitReply(e.text) : undefined);
  const bar = $derived(app.layout === 'computer');
  async function copy() {
    try {
      await navigator.clipboard.writeText(e.type === 'agent' ? replyText(e.text) : e.text);
      app.say(WC.copied);
    } catch {
      app.say(WC.copyFailed);
    }
  }
</script>

{#if bar}
  {#if engaged}
  <div class="mbar" role="toolbar" aria-label={WC.actions}>
    {#if !app.guest}
      <button class="mbk k" aria-label="Reply" data-tip="Reply" onmousedown={event => event.preventDefault()} onclick={event => {
        const target = event.currentTarget;
        const sel = window.getSelection();
        const row = target.closest('.agw, .msg');
        const selected = sel && row?.contains(sel.anchorNode) && row.contains(sel.focusNode) ? sel.toString().trim() : '';
        beginReply(app, id, replyTarget(app, target, selected, true));
      }}><Icon name="message-square" size={15} /></button>
    {/if}
    <UndoTurnKey {id} {e} bar {working} />
    {#if canUndo}
      <button class="mbk k" aria-label={WW.undoTo} aria-disabled={working} data-tip={working ? WW.undoWorking : undoTurn ? WUN.undoToTip : WW.undoTo} onclick={() => !working && (asking = 'undo')}><Icon name={undoTurn ? 'file' : 'undo-2'} size={15} /></button>
    {/if}
    {#if forks && e.type === 'user'}
      <span id="{descriptionId}-edit" class="sr">{WW.editText}</span>
      <button class="mbk k" aria-label={WW.editResend} data-tip="Edit and send in a new thread" aria-describedby="{descriptionId}-edit" onclick={() => { text = original?.text ?? ''; asking = 'edit'; }}><Icon name="pencil" size={15} /></button>
    {/if}
    {#if forks}
      <span id="{descriptionId}-fork" class="sr">Keeps the conversation through this message in a new thread.</span>
      <button class="mbk k" aria-label={WW.fork} data-tip="Start a new thread through this message" aria-describedby="{descriptionId}-fork" onclick={() => fork(app, id, e.id)}><Icon name="git-fork" size={15} /></button>
    {/if}
    {#if rememberable}
      <button class="mbk k" aria-label={WM.remember} data-tip={WM.remember} onpointerdown={pick} onclick={() => (noting = picked || rememberText(e, null))}><Icon name="bookmark" size={15} /></button>
    {/if}
    {#if forks && e.type === 'agent' && last && others.length}
      <Menu label={WW.retryWith} tip="Retry your last message in a new thread" cls="mbk k" align="end">
        {#snippet button()}<Icon name="refresh-cw" size={15} />{/snippet}
        <div class="mh">Retry in a new thread</div>
        {#each others as a (a.id)}
          <DropdownMenu.Item class="pi" onSelect={() => retryWith(app, id, a.id)}><AgentPic agentId={a.id} size={15} />{a.name}</DropdownMenu.Item>
        {/each}
      </Menu>
    {/if}
    {#if e.type === 'agent'}<VoiceSlot part="read" {e} bar />{/if}
    {#if e.type === 'agent'}<SideKeys {id} {e} bar />{/if}
    {#if e.text}
      <button class="mbk k" aria-label={WC.copy} data-tip={WC.copy} onclick={copy}><Icon name="copy" size={15} /></button>
    {/if}
  </div>
  {/if}
{/if}

{#if noting !== null}
  <NoteDialog title={WM.rememberIn(app.project(s?.projectId)?.name ?? '')} value={noting} onSave={(t) => remember(app, id, t)} onDone={() => (noting = null)} />
{/if}
{#if asking === 'undo'}
  <Ask title={WW.undoAsk} text={WW.undoText(name)} yes={WW.undoKey} onYes={() => { asking = null; void undoTo(app, id, e.id); }} onDone={() => (asking = null)} />
{:else if asking === 'edit'}
  <Ask title={WW.editTitle} text={WW.editText} yes={WW.editKey} wide disabled={!text.trim()} onYes={async () => { if (await editResend(app, id, e.id, withReply(text.trim(), original?.reply))) asking = null; }} onDone={() => (asking = null)}>
    <Retained {id} before={e.id} />
    <textarea class="field area bidi" bind:value={text} rows="5" aria-label={WW.editTitle}></textarea>
  </Ask>
{/if}
