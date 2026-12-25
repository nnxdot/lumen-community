<script lang="ts">
  import Daybreak from '../ui/Daybreak.svelte';
  // A bot's answer as a message (round 9's drawing): "Worked for…" above it, folding its steps; its words in a bubble on
  // the left; what the answer ended with under it (the threads it spoke of as cards, its sources, its pictures); a
  // failure as a bubble with its red edge. While it works with nothing said yet there is no empty bubble: the typing
  // dots stand for it.
  import { replyText } from '../screens/steps/reply-text';
  import type { AgentEntry, BotNote } from '../protocol/types';
  import Markdown from '../markdown/Markdown.svelte';
  import Icon from '../ui/Icon.svelte';
  import Steps from '../screens/Steps.svelte';
  import Attached from '../screens/Attached.svelte';
  import { openLink } from '../state/work.svelte';
  import { duration } from '../time';
  import ThreadCard from './ThreadCard.svelte';
  import { WBU } from './words-botsui';

  // `thread`: the bot's conversation, which its pictures and models are read from (round 17, lane visuals).
  let { e, parts, typing = false, thread }: { e: AgentEntry; parts?: BotNote; typing?: boolean; thread?: string } = $props();
  let open = $state(false);
  const steps = $derived(e.steps);
  const lead = $derived(e.state === 'working' ? WBU.workingNow : e.workedMs !== undefined ? WBU.workedFor(duration(e.workedMs)) : '');
  const sources = $derived(parts?.sources ?? []);
  const pictures = $derived(parts?.pictures ?? []);
  const threads = $derived(parts?.threads ?? []);
</script>

<div class="bbw"><Daybreak model={e.model} />
  {#if lead && steps.length}
    <div class="bwk" class:open>
      <button class="k" aria-expanded={open} onclick={() => (open = !open)}><Icon name="chevron-right" size={13} />{lead}</button>
      {#if open}<div class="bsteps"><Steps {steps} /></div>{/if}
    </div>
  {/if}
  {#if e.text.trim()}
    <div class="bub bb"><Markdown text={replyText(e.text, e.state === 'working')} streaming={e.state === 'working'} {thread} /></div>
  {:else if e.state === 'stopped' && !steps.length}
    <div class="bub bb quiet">{WBU.stopped}</div>
  {/if}
  {#if typing}<div class="bub bb typing" role="status" aria-label={WBU.workingNow}><i></i><i></i><i></i></div>{/if}
  {#if e.state === 'failed'}
    <div class="bub bb bad"><Icon name="circle-x" size={15} class="bad" /><span class="wrap">{e.failure?.message ?? WBU.failed}</span></div>
  {/if}
  {#if threads.length}
    <div class="tcards">{#each threads as id (id)}<ThreadCard {id} />{/each}</div>
  {/if}
  {#if pictures.length}<div class="bpics"><Attached list={pictures} /></div>{/if}
  {#if sources.length}
    <div class="bsrc" aria-label={WBU.sources}>
      <span class="bsh">{WBU.sources}</span>
      {#each sources as s (s.url)}
        <button class="lk k" data-tip={s.url} onclick={() => openLink(s.url)}><Icon name="arrow-up-right" size={13} /><span class="ell">{s.title}</span></button>
      {/each}
    </div>
  {/if}
</div>
