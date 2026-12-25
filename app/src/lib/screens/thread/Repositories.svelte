<script lang="ts">
  import Icon from '../../ui/Icon.svelte';
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import type { ThreadShell } from '../../protocol/types';
  import { bookmarks, keyOf, linkedSend, type Checkout } from './repositories';
  import CheckoutReview from './CheckoutReview.svelte';

  let { s, choices, close }: { s: ThreadShell; choices: Checkout[]; close: () => void } = $props();
  const app = useApp();
  const primary = $derived(choices[0]);
  const saved = $derived(bookmarks(app, s.machineId, primary.projectId));
  let dialog!: HTMLDialogElement;
  let links = $state<string[]>([]);
  let selected = $state<string[]>([]);
  let picking = $state(false);
  let query = $state('');
  const available = $derived(choices.slice(1).filter(c => !links.includes(keyOf(c))));
  const matches = $derived(available.filter(c => [c.name, c.path, c.branch].join(' ').toLowerCase().includes(query.trim().toLowerCase())));
  let reviewKey = $state('');
  let text = $state('');
  let pending = $state(false);
  let error = $state('');
  const linked = $derived(choices.slice(1).filter(c => links.includes(keyOf(c))));
  const repos = $derived([primary, ...linked]);
  const review = $derived(repos.find(c => keyOf(c) === reviewKey));
  const payload = $derived(linkedSend(s, repos, selected, text));
  const working = $derived(s.run === 'working' || s.run === 'waiting' || !!s.queued || !!s.waitingOn || !!s.attention.pendingId);

  onMount(() => {
    links = saved.read().filter(k => choices.slice(1).some(c => keyOf(c) === k));
    dialog.showModal();
  });
  function toggle(k: string) {
    links = links.includes(k) ? links.filter(x => x !== k) : [...links, k];
    selected = selected.filter(x => links.includes(x));
    saved.write(links);
    error = '';
  }
  async function send() {
    if (!payload || pending) return;
    pending = true;
    error = '';
    try {
      await app.engine.call('repos.send', payload);
      close();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      pending = false;
    }
  }
</script>

<dialog bind:this={dialog} aria-label="Linked repositories" onclose={close} oncancel={e => { if (pending) e.preventDefault(); }}>
  <header>
    <span class="badge"><Icon name="git-branch" size={19} /></span>
    <div class="identity"><strong>Repositories</strong><small>{app.machine(s.machineId)?.name}</small></div>
    <button class="ib k" disabled={pending} onclick={close} aria-label="Close"><Icon name="x" /></button>
  </header>
  {#if review}
    <button class="lk k" disabled={pending} onclick={() => reviewKey = ''}>← All repositories</button>
    {#key reviewKey}<CheckoutReview id={s.id} {primary} target={review} {working} bind:committing={pending} />{/key}
  {:else}
    <section aria-label="Repositories for this thread">
      {#each repos as c (keyOf(c))}
        <div class="repo" class:chosen={selected.includes(keyOf(c))}>
          {#if c === primary}
            <Icon name="folder" size={17} />
          {:else}
            <input type="checkbox" aria-label={'Include ' + c.name + ' in this message'} value={keyOf(c)} bind:group={selected} disabled={pending} />
          {/if}
          <div class="identity">
            <div class="name"><b>{c.name}</b>{#if c === primary}<span class="tag">{c.worktree ? 'Primary worktree' : 'Primary'}</span>{/if}</div>
            {#if c.branch}<small class="branch"><Icon name="git-branch" size={12} />{c.branch}</small>{/if}
            <small dir="ltr">{c.path}</small>
          </div>
          <button class="btn out sm k" disabled={pending} onclick={() => reviewKey = keyOf(c)}>Review</button>
          {#if c !== primary}<button class="ib k" aria-label={'Unlink ' + c.name} data-tip="Unlink" disabled={pending} onclick={() => toggle(keyOf(c))}><Icon name="x" size={14} /></button>{/if}
        </div>
      {/each}
      <button class="add k" aria-expanded={picking} disabled={pending || linked.length >= 4} onclick={() => picking = !picking}>
        <Icon name="plus" size={16} />Link a repository <span>{linked.length} / 4</span><Icon name={picking ? 'chevron-up' : 'chevron-down'} size={13} />
      </button>
      {#if picking}
        <div class="picker">
          {#if available.length > 5 || query}<input class="field" type="search" placeholder="Filter local projects" aria-label="Filter local projects" bind:value={query} />{/if}
          {#each matches as c (keyOf(c))}
            <div class="repo"><Icon name="folder" size={15} /><div class="identity">{c.name}<small dir="ltr">{c.path}</small></div>
              <button class="btn out sm k" disabled={pending || links.length >= 4} onclick={() => { toggle(keyOf(c)); query = ''; picking = false; }}>Link</button>
            </div>
          {:else}
            <p>{available.length ? 'No matching projects.' : 'Add another Git project on this computer to link it here.'}</p>
          {/each}
        </div>
      {/if}
    </section>
    {#if linked.length}
      <p>Select which linked folders the agent can edit for this message. Each uses its registered checkout. Regular sends and retries only use the primary repository.</p>
    {/if}
    {#if !['codex','claude'].includes(s.agentId) || s.access !== 'acceptEdits'}
      <p>Use Auto-edit with Claude Code or Codex to message across repositories. Review and commit are available here.</p>
    {:else if working}
      <p>Finish the current work and pending requests before sending or committing.</p>
    {:else if linked.length}
      <label>Message for {app.agentName(s.agentId)}{s.model ? ' · ' + s.model : ''} in this thread
        <textarea class="field" rows="3" bind:value={text} disabled={pending} placeholder="Describe the change across repositories"></textarea>
      </label>
      <p>Selected folders are shared with this agent. Replies can contain code visible to thread viewers and future agents. Undo covers only the primary checkout.</p>
      <button class="btn pri k" disabled={!payload || pending} onclick={send}>{selected.length ? 'Send to ' + (selected.length + 1) + ' repositories' : 'Select a linked repository'}</button>
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}
  {/if}
</dialog>

<style>
  dialog { position: fixed; inset: 0; margin: auto; padding: 20px; width: min(560px,94vw); max-height: 85dvh; overflow: auto;
    color: var(--color-tx); background: var(--color-raise); border: 1px solid var(--color-line); border-radius: var(--radius-16);
    box-shadow: var(--shadow-raise); font-size: 14px; white-space: normal; line-height: 1.45; text-align: start; }
  dialog::backdrop { background: var(--color-scrim-dialog); }
  header, .repo, .add, .branch, .name, .badge { display: flex; align-items: center; gap: 10px; }
  header { margin-bottom: 18px; font-size: 16px; }
  .badge { width: 38px; height: 38px; justify-content: center; border-radius: var(--radius-12); color: var(--color-acc-tx); background: var(--color-key-soft); }
  section { border: 1px solid var(--color-line); border-radius: var(--radius-12); overflow: hidden; }
  .repo, .add { padding: 12px 14px; }
  section > * + *, .picker .repo + .repo { border-top: 1px solid var(--color-line); }
  .repo.chosen, .add:hover { background: var(--color-key-soft); }
  .identity { flex: 1; overflow-wrap: anywhere; min-width: 0; }
  .name { flex-wrap: wrap; gap: 6px; }
  .tag { padding: 1px 7px; background: var(--color-key-soft); color: var(--color-acc-tx); font-size: 11px; border-radius: var(--radius-pill); }
  .add { width: 100%; color: var(--color-acc-tx); font-weight: 550; }
  .add span { margin-inline-start: auto; font-size: 12px; color: var(--color-m1); }
  .picker { max-height: 32dvh; overflow: auto; padding: 8px; }
  input[type=search] { width: 100%; }
  input[type=checkbox] { accent-color: var(--color-acc); width: 16px; height: 16px; }
  small { display: block; color: var(--color-m1); font-size: 12px; overflow-wrap: anywhere; }
  .branch { display: flex; gap: 4px; margin-block: 3px; }
  dialog :global(button:disabled) { opacity: .5; cursor: default; }
  dialog :global(textarea) { display: block; width: 100%; margin: 6px 0; font: inherit; }
  dialog :global(p), label { display: block; margin: 14px 0 0; font-size: 13px; color: var(--color-m1); }
  dialog :global([role=alert]) { color: var(--color-red); }
  dialog > .pri { margin-top: 12px; }
  @media(max-width: 460px) { dialog { padding: 14px; } .repo, .add { padding: 10px; gap: 6px; } }
</style>
