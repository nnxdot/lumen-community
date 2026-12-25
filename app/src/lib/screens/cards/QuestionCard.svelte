<script lang="ts">
  // THREAD-06: an agent's questions asked at once, on one card (the current Lumen's QuestionFlow): a chip for each
  // question across the top, each single choice or any that apply, words of the person's own beside them where the
  // question takes words, Next and Back between them, Send answers on the last, and Skip to leave it all to the
  // agent's judgment. 1 to 9 pick on the question in view; A is Next, then Send answers. R20-LUMIASK: `via` sends
  // the answers somewhere other than a listed thread (a bot's chat), with its own name.
  import type { QuestionPending } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import { knownShell } from '../../shell/index';
  import { addQuestionFiles, removeQuestionFile, advance, cardOf, choose, isAnswered, partsOf, setPage, setWords, skip, toggle, type AnswerVia } from './qstate.svelte';
  import { WK } from '../../words-cards';
  import { WC14 } from '../compose/words-r14';

  let { id, pd, phone = false, compact = false, via }: { id: string; pd: QuestionPending; phone?: boolean; compact?: boolean; via?: AnswerVia } = $props();
  const app = useApp();
  let input:HTMLInputElement|undefined=$state();
  async function pickFiles(){
    const i=page;
    if(!knownShell?.byPath){input?.click();return}
    try{await addQuestionFiles(app,pd,i,await knownShell.pickFiles())}catch(e){app.fail(e)}
  }
  const s = $derived(app.shells.get(id));
  const name = $derived(via?.name ?? app.agentName(s?.agentId));
  const parts = $derived(partsOf(pd));
  const c = $derived(cardOf(pd));
  const page = $derived(Math.min(c.page, parts.length - 1));
  const part = $derived(parts[page]);
  const last = $derived(page === parts.length - 1);
  const ready = $derived(isAnswered(pd, page));
  // No key caps where there is no keyboard.
  const touch = $derived(app.layout !== 'computer');
  const hint = $derived(part.multi ? WC14.pickThen : !part.choices.length ? (part.allowText ? WC14.wordsBelow : '') : touch ? WC14.howTap(!!part.allowText) : WC14.howClick(part.choices.length, !!part.allowText));
  const cols = $derived(phone || app.layout !== 'computer' ? '1fr' : part.choices.length === 1 ? '1fr' : part.choices.length === 2 ? '1fr 1fr' : null);
</script>

<div class="qcard" class:ph1={phone} class:compact>
  {#if parts.length > 1}
    <div class="qchips" role="tablist" aria-label={WK.questions(name, parts.length)}>
      {#each parts as p, i (i)}
        <button class="qchip k" class:on={i === page} class:done={i !== page && isAnswered(pd, i)} role="tab" aria-selected={i === page} onclick={() => setPage(pd, i)}>
          {#if i !== page && isAnswered(pd, i)}<Icon name="check" size={13} />{/if}<span class="ell">{p.header ?? WK.question(i + 1, parts.length)}</span>
        </button>
      {/each}
    </div>
  {/if}
  <p class="qq qbox">{part.text}</p>
  {#if part.choices.length && !part.multi}
    <!-- Round 14 (lane r14-thread, 25): a question that takes one answer, answered with one click: each choice a key of
         its own (its number too), which goes on to the next question, or sends every answer on the last. -->
    <div class="r10qk" role="group" aria-label={part.text}>
      {#each part.choices as ch, n (ch.id)}
        {@const on = (c.picks[page] ?? []).includes(ch.id)}
        <button class="r10qc k" class:going={on} aria-keyshortcuts={!touch && n < 9 ? 'Control+Shift+' + (n + 1) : undefined} onclick={() => choose(app, id, pd, page, ch.id, via)}>
          {#if !touch && n < 9}<span class="r10qn" aria-hidden="true">{n + 1}</span>{/if}
          <span class="r10ot"><b class="bidi">{ch.title}</b>{#if ch.detail}<small class="bidi">{ch.detail}</small>{/if}</span>
          {#if on}<Icon name="check" size={16} class="r10qa" />{:else}<Icon name="chevron-right" size={16} class="r10qa" />{/if}
        </button>
      {/each}
    </div>
  {:else if part.choices.length}
    {#if phone}<p class="qhow">{WK.anyThatApply}</p>{/if}
    <div class="opts" role="group" aria-label={part.text} style:grid-template-columns={cols}>
      {#each part.choices as ch, n (ch.id)}
        {@const on = (c.picks[page] ?? []).includes(ch.id)}
        <button class="opt k" class:on class:multi={part.multi} role="checkbox" aria-checked={on} onclick={() => toggle(pd, page, ch.id)}>
          <span class="cb" aria-hidden="true">{#if on}<Icon name="check" size={11} />{/if}</span>
          <span><b>{ch.title}{#if n < 9 && !touch}<Kbd k={'Ctrl+Shift+' + (n + 1)} />{/if}</b>{ch.detail ?? ''}</span>
        </button>
      {/each}
    </div>
  {/if}
  <!-- Round 14: in a thread the message box is the answer in words (its placeholder says so); only a phone's page of
       its own, with no box, keeps a field. -->
  {#if part.allowText && !via && !app.guest && app.has('question-files')}
    <div class="qattach">
      <input type="file" bind:this={input} multiple hidden onchange={e=>{
        void addQuestionFiles(app,pd,page,Array.from(e.currentTarget.files??[]));
        e.currentTarget.value='';
      }}/>
      <button class="lk k" disabled={c.uploading} onclick={pickFiles}><Icon name="paperclip" size={14}/>{c.uploading?'Uploading…':'Attach to answer'}</button>
      {#each c.files?.[page]??[] as f,i}
        {@const file=c.labels?.[f]??'Attachment '+(i+1)}
        <button class="btn out k" disabled={c.uploading} aria-label={'Remove '+file} onclick={()=>removeQuestionFile(pd,page,f)}><span class="ell bidi">{file}</span><Icon name="x" size={13}/></button>
      {/each}
      {#if !phone && !part.multi && c.files?.[page]?.length}
        <button class="btn pri k" disabled={c.uploading} onclick={()=>advance(app,id,pd)}>{last?WK.sendAnswers:WK.next}</button>
      {/if}
    </div>
  {/if}
  {#if part.allowText && phone}
    <input
      class="qwords"
      class:solo={!part.choices.length}
      placeholder={part.choices.length ? WK.orWords : WK.wordsOnly}
      aria-label="Answer"
      value={c.words[page] ?? ''}
      oninput={(e) => setWords(pd, page, (e.currentTarget as HTMLInputElement).value)}
      onkeydown={(e) => {
        if (e.key === 'Enter' && !e.isComposing) {
          e.preventDefault();
          void advance(app, id, pd, via);
        } else if (e.key === 'Escape') {
          e.stopPropagation();
          (e.currentTarget as HTMLInputElement).blur();
        }
      }}
      enterkeyhint={last ? 'send' : 'next'}
      autocomplete="off"
    />
  {/if}
  {#if !phone}
    <div class="r10qh">
      <p>{hint}</p>
      {#if part.multi}
        <button class="btn pri k" aria-disabled={!ready} data-tip={ready ? undefined : WK.pickEach} onclick={() => advance(app, id, pd, via)}>
          {#if last}<Icon name="send" size={15} />{WK.sendAnswers}{:else}{WK.next}<Icon name="arrow-right" size={15} />{/if}
          {#if !touch}<Kbd k="Ctrl+Shift+A" />{/if}
        </button>
      {/if}
      {#if page > 0}<button class="btn out k" onclick={() => setPage(pd, page - 1)}>{WK.back}</button>{/if}
      <button class="r10skip k" data-tip={WK.skipTip(name)} onclick={() => skip(app, id, pd, via)}>{WK.skip}</button>
    </div>
  {/if}
</div>

<style>
  :global(.ph) .qattach button.k{min-height:44px}
  .qattach{display:flex;flex-wrap:wrap;gap:6px;align-items:center;margin-block:4px}
  .qattach button{display:inline-flex;align-items:center;gap:5px;min-height:34px;max-width:100%}
</style>
