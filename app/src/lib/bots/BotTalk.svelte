<script lang="ts">
  // A bot's "How it answers" (round 9: BOTS-26, 40, 41, 42): quick answers, the model picked for each job, "working
  // on it", and after how long a job without progress is said to be stuck. Saved with the rest of its settings.
  import type { BotTalk } from '../protocol/types';
  import Icon from '../ui/Icon.svelte';
  import { WBU } from './words-botsui';

  // Round 13: `bare`, in its own section of the bot's Settings, which carries the head.
  let { talk = $bindable(), bare = false }: { talk: BotTalk; bare?: boolean } = $props();
  const bad = $derived(!(talk.stuckAfter >= 1 && talk.stuckAfter <= 60));
  const ROWS: ['quick' | 'pickModel' | 'sayWorking', string, string][] = [
    ['quick', WBU.quick, WBU.quickNote],
    ['pickModel', WBU.pickModel, WBU.pickModelNote],
    ['sayWorking', WBU.sayWorking, WBU.sayWorkingNote],
  ];
</script>

{#if !bare}<h4 class="hd">{WBU.talkHead}</h4>{/if}
<div class="card btalk">
  {#each ROWS as [k, label, note] (k)}
    <button class="fl sw k" role="switch" aria-checked={talk[k]} onclick={() => (talk[k] = !talk[k])}>
      <span class="bx" class:on={talk[k]}>{#if talk[k]}<Icon name="check" size={10} />{/if}</span>
      <span class="swt"><b>{label}</b><span>{note}</span></span>
    </button>
  {/each}
  <div class="srow">
    <label class="sl" for="bot-stuck">{WBU.stuckAfter}</label>
    <input id="bot-stuck" class="field bsnum" type="number" min="1" max="60" bind:value={talk.stuckAfter} />
    <span class="bunit">{WBU.minutes}</span>
  </div>
</div>
<p class="snote out" class:bad>{bad ? WBU.stuckBad : WBU.stuckNote(talk.stuckAfter)}</p>
