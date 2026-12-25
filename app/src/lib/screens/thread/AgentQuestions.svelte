<script lang="ts">
  import { useApp } from '../../state/context';
  import { work } from '../../state/work.svelte';
  import { findView } from '../../newthread/find.svelte';
  import Icon from '../../ui/Icon.svelte';
  import AgentIcon from '../../ui/AgentIcon.svelte';
  import { closeSide, showSide, sidesOf } from '../side/side.svelte';
  import { inColumn } from '../side/split.svelte';
  import type { Exchange } from './agent-questions';
  import HelperReply from './HelperReply.svelte';

  let { owner, rows }: { owner: string; rows: Exchange[] } = $props();
  const app = useApp();
  const sides = sidesOf(app);
  const column = inColumn();
  $effect(() => sides.load(owner));
  let expanded = $state<string | null>(null);
  const answered = $derived(rows.filter(row => row.answered).length);

  function openThread(id: string, entry?: string) {
    work(app).found = entry ?? null;
    if (id === owner) {
      closeSide();
      if (entry) findView.reveal?.(entry);
    } else if (app.phone) app.pushPage(id, 'thread');
    else app.select(id, 'thread');
  }
</script>

<section class="exchanges" aria-label="Agent messages">
  <header>
    <Icon name="messages-square" size={15} />
    <strong>Agent messages</strong>
    {#if answered}<span class="num">{answered} {answered === 1 ? 'reply' : 'replies'}</span>{/if}
  </header>
  {#each rows as { note, prompt, answered: ready } (note.id)}
    {@const side = sides.byOwner.get(owner)?.find(s => s.id === note.relatedThread)}
    {@const target = side ?? (note.relatedThread ? app.shells.get(note.relatedThread) : undefined)}
    {@const agent = target?.agentId ?? note.agentId}
    {@const name = app.agentName(agent)}
    {@const title = target?.title || name}
    {@const label = side && title.startsWith(name + ': ') ? title.slice(name.length + 2) || name : title}
    {@const inline = ready && side && note.relatedEntry}
    {@const direct = ready && !side && note.relatedEntry ? target : undefined}
    {@const open = expanded === note.id}
    {@const action = inline ? (open ? 'Hide reply' : 'Read reply') : open ? 'Hide details' : 'Details'}
    <div class="exchange">
      <div class="line">
        <AgentIcon agentId={agent} size={15} />
        <button class="summary k inset-toggle" aria-expanded={direct && !prompt ? undefined : open}
          onclick={() => direct && !prompt ? openThread(direct.id, note.relatedEntry) : expanded = open ? null : note.id}>
          <span class="copy">
            <strong class="ell bidi">{label}</strong>
            {#if prompt && !open}<span class="ell bidi">{prompt}</span>{/if}
          </span>
          {#if direct && !prompt}
            <span class="action">Open reply<Icon name="chevron-right" size={13} /></span>
          {:else}
            <span class="action">{action}<Icon name={open ? 'chevron-up' : 'chevron-down'} size={13} /></span>
          {/if}
        </button>
        {#if direct && prompt}
          <button class="lk k" aria-label="Open reply in {label}" onclick={() => openThread(direct.id, note.relatedEntry)}>Open reply<Icon name="chevron-right" size={13} /></button>
        {/if}
      </div>
      {#if open}
        <div class="content">
          {#if prompt}<div class="prompt bidi">{prompt}</div>{/if}
          {#if side && inline}
            {#key inline}<HelperReply thread={side.id} entry={inline} />{/key}
          {/if}
          {#if side && !column}
            <button class="lk k" onclick={() => showSide(owner, side.id)}>Open thread<Icon name="chevron-right" size={13} /></button>
          {:else if target && !side && !(ready && note.relatedEntry)}
            <button class="lk k" onclick={() => openThread(target.id, note.relatedEntry)}>Open thread<Icon name="chevron-right" size={13} /></button>
          {:else if !target}
            <span>Thread unavailable</span>
          {/if}
        </div>
      {/if}
    </div>
  {/each}
</section>

<style>
  .exchanges {
    margin-block: 12px;
    padding-inline: 12px;
    background: var(--color-raise);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-12);
    color: var(--color-m1);
    font-size: 13px;
    line-height: 1.45;
    container-type: inline-size;
  }
  header, .line, .summary, .action { display: flex; align-items: center; gap: 9px; }
  header { min-height: 36px; flex-wrap: wrap; }
  header span { margin-inline-start: auto; }
  strong { font-weight: 550; color: var(--color-tx); }
  .exchange { border-top: 1px solid var(--color-rule); }
  .summary { flex: 1; min-width: 0; min-height: 44px; padding-block: 8px; text-align: start; }
  .copy { flex: 1; min-width: 0; display: grid; gap: 2px; }
  .action { color: var(--color-acc-tx); gap: 4px; font-weight: 500; }
  .summary:hover .action { text-decoration: underline; }
  .content { color: var(--color-tx); display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px; padding: 2px 0 10px 24px; overflow-wrap: anywhere; }
  .prompt { color: var(--color-m1); white-space: pre-wrap; user-select: text; }
  .lk { justify-self: start; min-height: 32px; }
  :global(.ph) .lk { min-height: 44px; }
  @container (max-width: 360px) {
    .line, .summary { flex-wrap: wrap; gap: 5px; }
    .line > .lk { margin-inline-start: 20px; }
    .summary { flex-basis: calc(100% - 24px); }
    .copy { flex-basis: 130px; }
    .content { padding-inline-start: 0; }
  }
</style>
