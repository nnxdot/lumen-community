<script lang="ts">
  // r17-terms: a comment in a thread (a `comment` notice). A guest's reads as its device's, marked guest; the owner's
  // own as a note. Neither ever reached the agent, and the line says so. The owner (never a guest) may send its words
  // to the thread's agent as a message of her own.
  import type { NoticeEntry } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WT } from './words-terms';
  import './terms.css';

  let { e, id }: { e: NoticeEntry; id: string } = $props();
  const app = useApp();
  const c = $derived(e.comment);
  const agent = $derived(app.agentName(app.shells.get(id)?.agentId));
  let sent = $state(false);
  async function sendOn() {
    if (!c || sent) return;
    sent = (await app.send(id, c.text)) !== false;
    if (sent) app.say(WT.sentOn(agent));
  }
</script>

{#if c}
  <div class="tcm" class:guest={c.guest} data-comment={e.id}>
    <div class="tcmh">
      <Icon name="message-square-text" size={13} />
      <span class="tcmw">{c.guest ? WT.fromGuest(c.from ?? '') : WT.yourNote}</span>
      <span class="tcmt">{WT.commentTag}</span>
      <span class="sp"></span>
      <span class="tcmn">{WT.notToAgent}</span>
    </div>
    <p class="tcmx">{c.text}</p>
    {#if !app.guest}
      <div class="tcmk"><button class="btn out k" onclick={sendOn} aria-disabled={sent}>{WT.sendOn(agent)}</button></div>
    {/if}
  </div>
{/if}
