<script lang="ts">
  import DiscordBubble from '../bots/DiscordBubble.svelte';
  import { threadReport } from '../bots/discord-message';
  import { splitReply } from '../state/inline-reply';
  import InlineQuote from './thread/InlineQuote.svelte';
  import type { Attachment, Mention } from '../protocol/types';
  import MentionText from '../newthread/MentionText.svelte';
  import Attached from './Attached.svelte';
  import { messagePictures } from './compose/image-references';
  let { text, mentions, threadId, bubble = '', plain = false, files = [] }: {
    text: string; mentions?: Mention[]; threadId: string; bubble?: string; plain?: boolean; files?: Attachment[];
  } = $props();
  const report = $derived(!plain && !files.length && !mentions?.length ? threadReport(text) : null);
  const parsed = $derived(plain ? { text, reply: undefined } : splitReply(text));
  const body = $derived(messagePictures(parsed.text, files));
</script>

{#if report}
  <DiscordBubble message={report} forwarded />
{:else if text}<div class="bub {bubble}">{#if parsed.reply}<InlineQuote reply={parsed.reply} {threadId} />{/if}{#each body.parts as part}{#if plain}{part.words}{:else if part.words}<MentionText text={part.words} {mentions} {threadId} />{/if}{#if part.picture}<Attached inline list={[part.picture]} gallery={files} />{/if}{/each}</div>{/if}
{#if body.rest.length}<Attached list={body.rest} gallery={files} />{/if}
