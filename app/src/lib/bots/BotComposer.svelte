<script lang="ts">
  // A bot's message box (round 9: one line, as messaging): the composer's own pieces (its box, the + key, the attachment chips, Send and Stop), files
  // and pictures by the + key, by paste and by drop, the draft kept on this device. Enter sends, Shift+Enter is a line.
  // R20-LUMIASK: while the bot's question waits, what is typed answers it (the question in view on a card of several),
  // as a thread's message box does; attachments wait for the next message.
  import { tick } from 'svelte';
  import type { Bot } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { attach, attachPaths, clearDrafts, work } from '../state/work.svelte';
  import { knownShell } from '../shell/index';
  import DraftChips from '../screens/compose/DraftChips.svelte';
  import { bots } from './bots.svelte';
  import { WBT } from './words-bots';
  import VoiceSlot from '../voice/Slot.svelte';
  import { advance, cardOf, partsOf, setWords } from '../screens/cards/qstate.svelte';
  import { WBA } from './words-botask';

  let { bot }: { bot: Bot } = $props();
  const app = useApp();
  const b = bots(app);
  const wk = work(app);
  const dkey = $derived('bot:' + bot.id);
  const drafts = $derived(wk.drafts.get(dkey) ?? []);
  const uploading = $derived(drafts.some((d) => !d.attachment && !d.error));
  const ready = $derived(drafts.filter((d) => d.attachment).map((d) => d.attachment!.id));
  const canAttach = $derived(app.has('attachments'));
  const working = $derived(bot.run === 'working' || bot.run === 'waiting');
  const usable = $derived(bot.on && !b.paused);
  // R20-LUMIASK: the bot's question that waits now, in its open chat.
  const question = $derived.by(() => {
    const v = b.chat;
    const p = v?.id === bot.threadId ? v.pending[0] : undefined;
    return p?.type === 'question' ? p : undefined;
  });
  const qparts = $derived(question ? partsOf(question).length : 0);
  const qpage = $derived(question ? Math.min(cardOf(question).page, qparts - 1) : 0);
  const qwords = $derived(!!question && !!partsOf(question)[qpage]?.allowText);
  const placeholder = $derived(
    !usable ? (b.paused ? WBT.paused : WBT.askOff(bot.name)) : question ? (!qwords ? WBA.noWords(bot.name) : qparts > 1 ? WBA.ownWordsNext(bot.name, qpage + 1, qparts) : WBA.ownWords(bot.name)) : WBT.ask(bot.name),
  );
  // svelte-ignore state_referenced_locally
  let text = $state(b.draft(bot.id));
  let ta: HTMLTextAreaElement | undefined = $state();
  let fileIn: HTMLInputElement | undefined = $state();
  let dragging = $state(false);
  $effect(() => {
    void text;
    grow();
  });

  function grow() {
    if (!ta) return;
    ta.style.height = 'auto';
    ta.style.height = `${ta.scrollHeight}px`;
  }
  function onInput() {
    b.saveDraft(bot.id, text);
  }
  export async function say(t: string) {
    text = t;
    await send();
  }
  async function send() {
    const t = text.trim();
    if (question) return answer(t);
    if (!t || uploading || working || !usable || b.sending.has(bot.id)) return;
    const atts = ready;
    text = '';
    onInput();
    await tick();
    if (await b.send(bot.id, t, atts)) {
      clearDrafts(app, dkey, atts);
    } else if (!b.draft(bot.id)) { text = t; onInput(); }
  }
  /** Words typed while the bot's question waits: its answer, or the answer to the question in view on a card of
   *  several (then on to the next, or every answer sent on the last). */
  async function answer(t: string) {
    const pd = question;
    if (!pd || !t || !usable) return;
    if (!qwords) return app.warn(WBA.noWords(bot.name));
    setWords(pd, qpage, t);
    text = '';
    onInput();
    await tick();
    const ok = await advance(app, bot.threadId, pd, b.via(bot));
    // Sent (or on to the next question): the words are the card's now. Refused: they come back to the box.
    if (ok === false && !b.draft(bot.id)) { text = t; onInput(); }
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      void send();
    }
  }
  function pickFiles() {
    const s = knownShell;
    if (!s?.byPath) return fileIn?.click();
    void s.pickFiles().then((paths) => paths.length && attachPaths(app, dkey, paths));
  }
  function files(list: FileList | File[] | null | undefined) {
    if (list?.length && canAttach) attach(app, dkey, Array.from(list));
  }
  function onPaste(e: ClipboardEvent) {
    const f = e.clipboardData?.files;
    if (f?.length && canAttach) {
      e.preventDefault();
      files(f);
    }
  }
  function onDrag(e: DragEvent) {
    if (!canAttach || !e.dataTransfer?.types.includes('Files')) return;
    e.preventDefault();
    dragging = e.type !== 'dragleave';
  }
  function onDrop(e: DragEvent) {
    dragging = false;
    if (!e.dataTransfer?.files.length || !canAttach) return;
    e.preventDefault();
    files(e.dataTransfer.files);
  }
  $effect(() => {
    const s = knownShell;
    if (!s?.byPath || !canAttach) return;
    return s.onFileDrop(
      (paths) => ta?.isConnected && attachPaths(app, dkey, paths),
      (on) => (dragging = on),
    );
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="comp botcomp one" class:drop={dragging} class:lit={!!text.trim() || ready.length > 0} ondragover={onDrag} ondragenter={onDrag} ondragleave={onDrag} ondrop={onDrop} role="group" aria-label={placeholder}>
  {#if drafts.length}
    <DraftChips {drafts} {dkey} thread={bot.threadId} {ta} {text} change={(value) => { text = value; onInput(); }} />
  {/if}
  <div class="bcr">
    {#if canAttach}
      <button class="ib k batt" aria-label={WBT.attach} data-tip={WBT.attach} aria-disabled={!usable} onclick={() => usable && pickFiles()}><Icon name="plus" /></button>
    {/if}
    <textarea bind:this={ta} bind:value={text} rows="1" {placeholder} aria-label={placeholder} disabled={!usable} oninput={onInput} onkeydown={onKey} onpaste={onPaste}></textarea>
    {#key bot.id}<VoiceSlot part="dictate" field={ta} size={app.layout === 'computer' ? 'pc' : 'touch'} disabled={!usable || !!app.guest || (!!question && !qwords)} />{/key}
    {#if working}
      <button class="stop k" aria-label={WBT.stop} data-tip={WBT.stop} onclick={() => b.stop(bot.id)}><Icon name="square" size={12} fill /></button>
    {/if}
    <button class="send k" aria-label={WBT.send} data-tip="{WBT.send}|↵" aria-disabled={!text.trim() || !usable || (question ? !qwords : uploading || working)} onclick={() => send()}><Icon name="arrow-up" /></button>
  </div>
  {#if canAttach}
    <input bind:this={fileIn} type="file" multiple hidden onchange={() => { files(fileIn?.files); if (fileIn) fileIn.value = ''; }} />
  {/if}
</div>
