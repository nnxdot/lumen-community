<script lang="ts">
  import Icon from '../ui/Icon.svelte';
  import ThreadArt from '../ui/ThreadArt.svelte';
  import { openLink } from '../state/link';
  import type { DiscordMessage } from './discord-message';

  let { message, review = false, forwarded = false }: { message: DiscordMessage; review?: boolean; forwarded?: boolean } = $props();
  const count = $derived(message.posts.length);
  const files = $derived(message.posts.flatMap(p => p.files));
  const fileKind = $derived(files.length === 1 ? files[0].icon : 'file');
  let expanded = $state(false);
</script>

<div class="bub bmine discord-message" class:report={count > 0} class:review>
  <div class="origin">
    <span class="art"><ThreadArt kind="discord" /></span>
    <div>
      <strong>{review ? 'Forward a report' : forwarded ? 'Discord report via Lumi' : 'From Discord'}</strong>
      {#if message.partial}<span class="partial">Partial report</span>{/if}
      <p class="request bidi">{message.request}</p>
    </div>
  </div>
  {#if count}
    <button class="summary k" aria-expanded={expanded} onclick={() => expanded = !expanded}>
      <Icon name="message-square" size={16} />
      <span>{count} quoted {count === 1 ? 'message' : 'messages'}</span>
      {#if files.length}
        <span class="files">
          <Icon name={fileKind === 'file' ? 'paperclip' : fileKind} size={15} />
          {files.length} {files.length > 1 ? 'files' : fileKind === 'play' ? 'video' : fileKind}
        </span>
      {/if}
      <Icon name={expanded ? 'chevron-up' : 'chevron-down'} size={15} />
    </button>
    {#if expanded}
      {#each message.posts as item}
        <div class="discord-post">
          {#if item.text}<p class="bidi">{item.text}</p>{/if}
          {#each item.files as file}
            <button class="attachment k" aria-label={'Open ' + file.name + ' in browser'} title={file.name} onclick={() => openLink(file.url)}>
              <span class="file-icon"><Icon name={file.icon} size={16} /></span>
              <bdi class="filename"><span class="ell">{file.stem}</span>{file.extension}</bdi>
              <Icon name="arrow-up-right" size={15} />
            </button>
          {/each}
        </div>
      {/each}
    {/if}
  {/if}
</div>

<style>
  .discord-message.bmine {
    --ink: color-mix(in oklch, var(--color-blue), var(--color-bot));
    --tint: color-mix(in srgb, var(--ink) 11%, transparent);
    padding: 0;
    white-space: normal;
    text-align: start;
    width: fit-content;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-12);
    color: var(--color-tx);
    background: var(--color-raise);
  }
  .discord-message.report { width: 390px; }
  .discord-message.bmine.review {
    width: 100%;
    max-width: 100%;
    border: none;
    background: transparent;
  }
  .review .origin { background: transparent; padding: 0 0 10px; }
  .review .summary.k { padding-inline: 0; }
  .review .discord-post { margin: 4px 0 10px; }
  .origin {
    display: grid;
    grid-template-columns: 38px minmax(0, 1fr);
    gap: 9px;
    background: linear-gradient(105deg, var(--tint), transparent 90%);
    padding: 11px 14px 11px 12px;
    border-radius: inherit;
    align-items: start;
  }
  .report .origin { border-bottom-left-radius: 0; border-bottom-right-radius: 0; }
  .art { color: var(--ink); }
  .origin strong { font-size: 14px; font-weight: 620; }
  .partial { color: var(--color-m1); font-size: 12.5px; margin-inline-start: 8px; }
  .discord-message p {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .summary, .files, .attachment {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .summary.k {
    min-height: 36px;
    background: transparent;
    border-top: 1px solid var(--color-rule);
    color: var(--color-m1);
    width: 100%;
    padding: 6px 13px;
    font-size: 12.5px;
    font-weight: 500;
    flex-wrap: wrap;
  }
  .summary :global(.ic) { color: var(--color-m1); }
  .summary > :global(.ic:last-child) { margin-inline-start: auto; }
  .files { gap: 4px; margin-inline-start: 6px; }
  .discord-post {
    margin: 0 14px 14px;
    border-inline-start: 2px solid color-mix(in srgb, var(--ink) 45%, transparent);
    padding-inline-start: 11px;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    font-size: 13px;
    line-height: 1.5;
  }
  .attachment {
    width: 100%;
    background: var(--tint);
    color: var(--color-tx);
    padding: 6px 10px 6px 7px;
    min-height: 36px;
    border-radius: var(--radius-10);
    font-size: 12.5px;
    font-weight: 500;
  }
  .file-icon {
    display: grid;
    place-items: center;
    flex: none;
    width: 24px;
    height: 24px;
    background: var(--ink);
    color: var(--color-raise);
    border-radius: var(--radius-pill);
  }
  .attachment > :global(.ic) { flex: none; margin-inline-start: auto; color: var(--color-m1); }
  .filename { display: flex; min-width: 0; white-space: nowrap; overflow-wrap: normal; }
  .filename .ell { min-width: 0; }
  @media (hover: hover) {
    .attachment:hover { background: color-mix(in srgb, var(--ink) 18%, transparent); }
    .summary.k:hover { color: var(--color-tx); }
  }
  @media (pointer: coarse) {
    .discord-message.bmine { max-width: 96%; }
    .attachment, .summary.k { min-height: 44px; font-size: 13px; }
    .discord-post { font-size: 14px; }
  }
</style>
