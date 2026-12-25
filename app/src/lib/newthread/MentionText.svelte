<script lang="ts">
  // A message's words with the threads it names drawn as chips that open them (round 9, THREAD-09), and (r20-mentions)
  // the models and projects it named drawn the same way, each saying what it did: "Asks Opus 5.5 as a helper", "Lets
  // the agent read DEMOServer", or that the project was on another computer. Text without a mention is drawn as it is.
  import type { Mention } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WN } from '../words-newthread';
  import { chipWords, kindParts } from './mention-kinds';
  import { parts } from './mention-threads';
  import './newthread.css';

  let { text, mentions, threadId }: { text: string; mentions?: Mention[]; threadId?: string } = $props();
  const app = useApp();
  const ks = $derived(kindParts(text, mentions));
  function go(e: MouseEvent, id: string) {
    e.stopPropagation();
    if (!app.shells.has(id)) return;
    if (app.phone) app.pushPage(id, 'thread');
    else app.select(id, 'thread');
  }
</script>

{#each ks as k, j (j)}{#if k.mention}{@const words = chipWords(app, threadId, k.mention)}<span class="mnt mnk" class:gone={k.mention.reach === 'away' || k.mention.reach === 'gone'} role="img" aria-label="{k.text}: {words}" data-tip={words} data-mention={k.mention.kind}><Icon name={k.mention.kind === 'model' ? 'users' : 'folder'} size={12} /><span class="bidi">{k.text}</span></span>{:else}{#each parts(k.text) as p, i (i)}{#if p.threadId}{@const gone = !app.shells.has(p.threadId)}<button class="mnt k" class:gone aria-disabled={gone} data-tip={gone ? undefined : WN.openMention(p.text.slice(1))} onclick={(e) => go(e, p.threadId!)}><Icon name="message-square-text" size={12} /><span class="bidi">{p.text}</span></button>{:else}{p.text}{/if}{/each}{/if}{/each}
