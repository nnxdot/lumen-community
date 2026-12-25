<script lang="ts">
  // An edit's own change, opened from its step in the turn (THREAD-02, HELPERS.md): its lines in colour, as the
  // Review pane draws them (UI-RULES 6, diff line), the first 60 until Show all; then Ask About This and Fix This,
  // which put the change as a quote in the thread's message box and send nothing, and Open in Changes, where the
  // thread's changes are listed for review. Revert and Stage are not here: the engine has no way to do either for one
  // file yet.
  // r12-activity (6): opened, the change is a card that takes its step's row, headed by the file and its tools: the
  // fold chevron (back to the row), the file's name and counts, Copy (the file's new text, or the change where the file
  // is gone or can't be read), Open (in the editor the computer the files are on offers, else in Files), and Viewed,
  // the very mark the review keeps for the file.
  import { onMount } from 'svelte';
  import type { Step } from '../../protocol/types';
  import { editCounts } from '../thread/changes';
  import { useApp } from '../../state/context';
  import { stepsCss, useStepsCss } from './css.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Path from '../../ui/Path.svelte';
  import CodeLine from '../../code/CodeLine.svelte';
  import { W, n0 } from '../../words';
  import { WS } from '../../words-steps';
  import { WSH } from '../../words-diffhead';
  import { putInComposer, quoteOf } from './subagents';
  import { fileTools, sameFile, type FileTools } from './diffhead';

  let { step, onfold, focus = false }: { step: Step; onfold: () => void; focus?: boolean } = $props();
  const app = useApp();
  useStepsCss();
  const SHOW = 60;
  let all = $state(false);
  const lines = $derived(step.diff ?? []);
  const totals = $derived(editCounts(step));
  const shown = $derived(all ? lines : lines.slice(0, SHOW));
  const numbered = $derived(lines.some((l) => l.old !== undefined || l.new !== undefined));
  // A phone's and a Fold's diff has one gutter (UI-RULES 13), from the same two cells: phone.css shows one of them.
  const path = $derived(step.path ?? '');
  const id = $derived(app.detail?.id);
  const s = $derived(id ? app.shells.get(id) : undefined);
  // Open in Changes: only where the thread's changes are listed for review now.
  const canOpen = $derived(!!s && s.attention.kind === 'review' && !s.done && !!path);
  const sign = (k: string) => (k === 'add' ? '+' : k === 'del' ? '−' : '');

  // The head's tools: where the file is (relative to the thread's folder), the editor to open it in, its Viewed mark.
  let tools = $state.raw<FileTools | null>(null);
  const reviewed = $derived(!!s?.change?.files);
  $effect(() => {
    const [t, p, r] = [id, path, reviewed];
    if (!t || !p) return;
    let live = true;
    void fileTools(app, t, p, r).then((x) => live && (tools = x));
    return () => void (live = false);
  });
  const rel = $derived(tools?.rel ?? path);
  const vfile = $derived(tools?.review ? [...tools.review.files.values()].find((f) => sameFile(path, f.file.path)) : undefined);
  const openTip = $derived(tools?.editor ? WSH.inEditor(tools.editor.name) : tools?.files ? WSH.inFiles : '');

  let fold: HTMLButtonElement | undefined = $state();
  onMount(() => {
    if (focus) fold?.focus({ preventScroll: true });
  });

  const frame = () => new Promise((r) => requestAnimationFrame(r));
  /** Into the thread's message box; from a request's steps, where there is none, the conversation opens first. */
  async function put(fix: boolean) {
    const words = quoteOf(path, lines, fix);
    if (putInComposer(words) || !id) return;
    app.toThread(id);
    for (let i = 0; i < 40; i++) {
      await frame();
      if (putInComposer(words)) return;
    }
  }
  async function openChanges() {
    if (!id) return;
    app.toItem(id);
    const rv = (await import('../../state/review.svelte')).reviewFor(app, id);
    // The file opened and in view once the pane has drawn it.
    for (let i = 0; i < 40; i++) {
      await frame();
      const head = document.querySelector<HTMLElement>(`[data-cx="f:${CSS.escape(path)}"]`);
      if (head) {
        if (!rv.files.get(path)?.open) rv.toggle(path);
        head.scrollIntoView({ block: 'start' });
        return;
      }
    }
  }
  /** The change as a unified diff: what Copy gives where the file's own text can't be read. */
  const asDiff = () => lines.map((l) => (l.kind === 'hunk' ? l.text : `${l.kind === 'add' ? '+' : l.kind === 'del' ? '-' : ' '}${l.text}`)).join('\n');
  async function copy() {
    const text = tools ? await tools.read() : null;
    app.copy(text ?? asDiff());
    app.say(text === null ? WSH.copiedDiff : WSH.copiedFile);
  }
</script>

{#if stepsCss.ready}
<div class="sdf" data-sd-card={step.id}>
  <div class="sdcard">
    <div class="sdh">
      <button class="ib k sdfold" bind:this={fold} data-sd={step.id} aria-expanded="true" aria-label={W.fold(rel)} data-tip={WSH.fold} onclick={onfold}><Icon name="chevron-down" size={14} /></button>
      <Icon name="file-diff" size={14} class="sdfi" />
      <span class="sdp"><Path path={rel} /></span>
      {#if totals.add !== undefined}<span class="ad">+{n0(totals.add)}</span>{/if}{#if totals.del !== undefined}<span class="rm">−{n0(totals.del)}</span>{/if}
      <span class="sdsp"></span>
      <button class="ib k sdtk" aria-label={WSH.copyLabel(rel)} data-tip={WSH.copy} onclick={copy}><Icon name="copy" size={14} /></button>
      {#if openTip}<button class="ib k sdtk" aria-label={`${openTip}: ${rel}`} data-tip={openTip} onclick={() => tools?.open()}><Icon name="external-link" size={14} /></button>{/if}
      {#if vfile && tools?.review}
        <button class="vw k sdvw" class:on={vfile.file.viewed} role="checkbox" aria-checked={vfile.file.viewed} aria-label={WSH.viewedLabel(rel)} data-tip={WSH.viewedTip} onclick={() => tools?.review?.viewed(vfile.file.path)}>
          <Icon name={vfile.file.viewed ? 'check' : 'eye'} size={13} /><span class="vl">{W.viewed}</span>
        </button>
      {/if}
    </div>
    <div class="sdl" class:nonum={!numbered} role="group" aria-label={path}>
      {#each shown as l, i (i)}
        <div class="ln {l.kind}">
          {#if l.kind === 'hunk'}
            {#if numbered}<span></span><span></span>{/if}<span class="sg"></span><code>{l.text === '@@' ? '' : l.text}</code>
          {:else}
            {#if numbered}<span>{l.old !== undefined ? n0(l.old) : ''}</span><span>{l.new !== undefined ? n0(l.new) : ''}</span>{/if}
            <span class="sg">{sign(l.kind)}</span><code><CodeLine text={l.text} lang={path} /></code>
          {/if}
        </div>
      {/each}
      {#if lines.length > SHOW && !all}
        <button class="sdm lk k" onclick={() => (all = true)}>{WS.showAll(lines.length)}</button>
      {:else if step.diffMore}
        <p class="sdm">{WS.notKept(step.diffMore)}</p>
      {/if}
    </div>
  </div>
  <div class="sdk">
    <button class="btn out sm k" onclick={() => put(false)}><Icon name="message-square" size={14} />{WS.askAbout}</button>
    <button class="btn out sm k" onclick={() => put(true)}><Icon name="square-pen" size={14} />{WS.fixThis}</button>
    {#if canOpen}<span class="sdsp"></span><button class="lk k" onclick={openChanges}>{WS.openInChanges}<Icon name="arrow-up-right" size={14} /></button>{/if}
  </div>
</div>
{/if}
