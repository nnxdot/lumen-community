<script lang="ts">
  // A call in a bot's chat, as one entry (bots-call.png 3: "When you hang up, the call lands in the chat as one entry
  // with what was said"): how long it was and how much was said; opened, what was said, hers and the bot's.
  import type { Bot, Entry, NoticeEntry } from '../protocol/types';
  import { saidIn, highlights } from './calls';
  import { speakable } from './speech';
  import { clockOf, WV } from './words-voice';
  import VIcon from './VIcon.svelte';

  let { e, all, bot }: { e: NoticeEntry; all: Entry[]; bot: Bot } = $props();
  const said = $derived(saidIn(all, e.bot?.since ?? e.at, e.at));
  const recap = $derived(highlights(said));
  let open = $state(false);
  const len = $derived(clockOf(e.bot?.seconds ?? 0));
  const time = $derived(new Date(e.at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }));
</script>

<div class="vcentry">
  <button class="vceh k" aria-expanded={open} disabled={!said.length} onclick={() => (open = !open)}>
    <span class="vcei"><VIcon name="phone" size={14} /></span>
    <span class="vcet"><b class="num">{WV.callLine(len)}</b><span>{said.length ? WV.callWhat(said.length) : WV.nothingSaid} · <time>{time}</time></span></span>
    {#if said.length}<VIcon name={open ? 'chevron-up' : 'chevron-down'} size={14} class="vcec" />{/if}
  </button>
  {#if open}
    <div class="recap">
      {#if recap.topic}<b>Call recap</b><p>{recap.topic}</p>{/if}
      {#if recap.outcome}<p>{bot.name} · {recap.outcome}</p>{/if}
      {#if recap.actions.length}<b>Suggested next steps</b>{#each recap.actions as a}<p>• {a}</p>{/each}{/if}
    </div>
    <ol class="vcel" aria-label={open ? WV.hideSaid : WV.showSaid}>
      {#each said as s (s.id)}
        <li class:me={s.who === 'me'}><b>{s.who === 'me' ? WV.you : bot.name}</b><span class="bidi">{s.who === 'bot' ? speakable(s.text, 600) : s.text}</span></li>
      {/each}
    </ol>
  {/if}
</div>

<style>.recap{padding:12px;background:var(--color-acc-pale);border-radius:var(--radius-14);font-size:13px;overflow-wrap:anywhere}.recap p{margin:3px 0}</style>
