<script lang="ts">
  import { Dialog, DropdownMenu } from 'bits-ui';
  import { tick } from 'svelte';
  import type { SavedPrompt } from '../protocol/types';
  import DialogHead from '../ui/DialogHead.svelte';
  import Menu from '../ui/Menu.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { loadPrompts, movePrompt, putPrompt, removePrompt } from '../state/work.svelte';
  import { promptParts } from './compose/saved-prompts';
  import { W } from '../words';
  import { WW } from '../words-work';

  let { onDone, onInsert }: { onDone: () => void; onInsert?: (text: string) => void } = $props();
  const app = useApp();
  let open = $state(true);
  let editing = $state<{ id?: string; name: string; text: string } | null>(null);
  let saving = $state(false);
  let query = $state('');
  // Limit mounted menu triggers. Filtering always searches the full library.
  const batch = 30;
  let limit = $state(batch);
  function moreRows() {
    if (listBox && limit < shown.length && listBox.scrollHeight - listBox.scrollTop - listBox.clientHeight < 480) limit += batch;
  }
  let picked = $state<string | null>();
  let listBox = $state<HTMLDivElement>();
  let nameField = $state<HTMLInputElement>();
  let inserting = false;
  $effect(() => void loadPrompts(app));
  const list = $derived(app.prompts ?? []);
  const needle = $derived(query.trim().toLowerCase());
  const shown = $derived(needle ? list.filter(p => p.name.toLowerCase().includes(needle) || p.text.toLowerCase().includes(needle)) : list);
  const expanded = $derived(picked === null ? null : shown.find(p => p.id === picked)?.id ?? shown[0]?.id);

  function motif(name: string) {
    if (/review|code|test|debug|diff|fix|refactor/i.test(name)) return 'code';
    if (/discord|send|release|changelog|email|announce|post/i.test(name)) return 'send';
    return 'write';
  }
  async function reveal(id: string) {
    limit = Math.max(limit, shown.findIndex(p => p.id === id) + batch);
    picked = id;
    await tick();
    const row = listBox?.querySelector<HTMLElement>('.expanded');
    row?.scrollIntoView({ block: row.offsetHeight > (listBox?.clientHeight ?? 0) ? 'start' : 'nearest' });
  }
  async function edit(p?: SavedPrompt) {
    editing = p ? { id: p.id, name: p.name, text: p.text } : { name: '', text: '' };
    await tick();
    nameField?.focus();
  }
  async function save() {
    if (saving || !editing?.name.trim() || !editing.text.trim()) return;
    saving = true;
    const saved = await putPrompt(app, { ...editing, name: editing.name.trim(), text: editing.text.trim() });
    saving = false;
    if (saved) {
      editing = null;
      query = '';
      await reveal(saved.id);
    }
  }
  async function duplicate(p: SavedPrompt) {
    const copy = await putPrompt(app, { name: Array.from(p.name).slice(0, 195).join('') + ' copy', text: p.text });
    if (copy) await reveal(copy.id);
  }
  function apply(text: string) {
    if (!onInsert) return void app.copy(text);
    inserting = true;
    open = false;
    onDone();
    onInsert(text);
  }
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && onDone()}>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim" />
    <Dialog.Content class="dialog ask wide prompt-library" aria-describedby={undefined} onCloseAutoFocus={e => { if (inserting) e.preventDefault(); }}>
      <DialogHead title={WW.prompts}>
        {#snippet actions()}
          {#if !editing}
            <button class="btn pri k create" aria-label={WW.newPrompt} onclick={() => edit()}><Icon name="plus" size={14} />New</button>
          {/if}
        {/snippet}
      </DialogHead>
      {#if editing}
        <form onsubmit={(e) => { e.preventDefault(); void save(); }}>
          <label class="lab" for="sp-name">{WW.promptName}</label>
          <input id="sp-name" class="field bidi" bind:this={nameField} bind:value={editing.name} />
          <label class="lab" for="sp-text">{WW.promptText}</label>
          <textarea id="sp-text" class="field area bidi" rows="5" bind:value={editing.text} placeholder={'Write your prompt. Use {{topic}} for a placeholder.'}></textarea>
          <div class="row">
            <button type="button" class="btn out k" disabled={saving} onclick={() => (editing = null)}>{W.cancel}</button>
            <button type="submit" class="btn pri k" aria-disabled={saving || !editing.name.trim() || !editing.text.trim()}>{WW.save}</button>
          </div>
        </form>
      {:else}
        <label class="find-prompt">
          <Icon name="search" size={16} />
          <input type="search" aria-label="Find a prompt" placeholder="Find a prompt…" bind:value={query} oninput={() => { picked = undefined; limit = batch; if (listBox) listBox.scrollTop = 0; }} />
        </label>
        <div class="prompt-list" bind:this={listBox} onscroll={moreRows}>
          {#each shown.slice(0, limit) as p, i (p.id)}
            {@const show = expanded === p.id}
            {@const art = motif(p.name)}
            <div class="prompt-card" class:expanded={show} data-motif={art}>
              <div class="prompt-head">
                <button class="preview-key k" aria-expanded={show} aria-label={p.name} onclick={() => show ? picked = null : reveal(p.id)}>
                  <span class="pages" aria-hidden="true">
                    <span>
                      {#if art === 'send'}<Icon name="send" size={16} />
                      {:else}
                        <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round" stroke-linecap="round">
                          {#if art === 'code'}<path d="M6 5.5 1.5 10 6 14.5M14 5.5l4.5 4.5-4.5 4.5M12 3l-4 14" />
                          {:else}<path d="M8 3c.6 5.8 1.2 6.4 7 7-5.8.6-6.4 1.2-7 7-.6-5.8-1.2-6.4-7-7 5.8-.6 6.4-1.2 7-7ZM16 1v6m-3-3h6" />{/if}
                        </svg>
                      {/if}
                    </span>
                  </span>
                  <span class="caption">
                    <b class="bidi" class:ell={!show}>{p.name}</b>
                    {#if !show}<span class="ell bidi">{p.text.slice(0, 240)}</span>{/if}
                  </span>
                </button>
                <button class="ib k pin-prompt" aria-pressed={!!p.favorite} aria-label="Favorite: {p.name}" onclick={() => putPrompt(app, { id: p.id, name: p.name, text: p.text, favorite: !p.favorite })}>
                  <Icon name="star" size={16} />
                </button>
                <Menu label="More: {p.name}" cls="ib k more-prompt" popCls="prompt-options">
                  {#snippet button()}<Icon name="ellipsis" size={16} />{/snippet}
                  <DropdownMenu.Item class="pi" onSelect={() => edit(p)}><Icon name="pencil" />{W.edit}</DropdownMenu.Item>
                  <DropdownMenu.Item class="pi" onSelect={() => duplicate(p)}><Icon name="copy" />Duplicate</DropdownMenu.Item>
                  {#if !needle}
                    <DropdownMenu.Item class="pi" disabled={!i || !!list[i-1].favorite !== !!p.favorite} onSelect={() => movePrompt(app, p.id, -1)}><Icon name="chevron-up" />{WW.up}</DropdownMenu.Item>
                    <DropdownMenu.Item class="pi" disabled={!list[i+1] || !!list[i+1].favorite !== !!p.favorite} onSelect={() => movePrompt(app, p.id, 1)}><Icon name="chevron-down" />{WW.down}</DropdownMenu.Item>
                  {/if}
                  <DropdownMenu.Separator class="sepr" />
                  <DropdownMenu.Item class="pi red" onSelect={() => removePrompt(app, p.id)}><Icon name="x" />Delete</DropdownMenu.Item>
                </Menu>
              </div>
              {#if show}
                <div class="prompt-body bidi">{#each promptParts(p.text) as part}{#if part.slot}<mark>{part.value}</mark>{:else}{part.value}{/if}{/each}</div>
                <div class="prompt-actions">
                  <button class="btn k" onclick={() => edit(p)}><Icon name="pencil" size={14} />{W.edit}</button>
                  <button class="btn k use-prompt" onclick={() => apply(p.text)}>{onInsert ? 'Insert' : W.copy}<Icon name={onInsert ? 'corner-down-left' : 'copy'} size={14} /></button>
                </div>
              {/if}
            </div>
          {:else}
            <div class="emptybox" role="status">
              {#if needle}No matching prompts{:else if app.prompts}<b>{WW.noPrompts[0]}</b><br />{WW.noPrompts[1]}{:else}Loading…{/if}
            </div>
          {/each}
        </div>
      {/if}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  :global(.dialog.ask.prompt-library) {
    display: flex;
    flex-direction: column;
    padding-bottom: 10px;
    color: var(--color-tx);
  }
  :global(.pop.prompt-options) { z-index: 45; }
  :global(:root .dialog.prompt-library .dlh) {
    gap: 6px;
    border: none;
    margin-bottom: 2px;
  }
  .create { margin-inline-start: auto; }
  .find-prompt {
    display: flex;
    align-items: center;
    flex: none;
    gap: 8px;
    padding-inline: 11px;
    min-height: 36px;
    background: color-mix(in srgb, var(--color-key-soft) 54%, transparent);
    color: var(--color-m1);
    border-radius: var(--radius-10);
  }
  .find-prompt:focus-within { outline: 2px solid var(--color-acc-ring); }
  .find-prompt input {
    width: 100%;
    min-width: 0;
    font-size: 13px;
    color: var(--color-tx);
    outline: none;
    background: transparent;
  }
  .find-prompt input::placeholder { color: var(--color-m2); }
  .prompt-list {
    margin: 8px -6px 0;
    padding: 2px;
    overflow-y: auto;
    overscroll-behavior: contain;
    max-height: 466px;
    container-type: inline-size;
  }
  .prompt-card {
    --tone: var(--color-amber);
    border: 1px solid transparent;
    border-radius: var(--radius-14);
    padding: 5px 6px 5px 10px;
  }
  [data-motif='code'] { --tone: var(--color-green); }
  [data-motif='send'] { --tone: var(--color-syn-kw); }
  .prompt-card + .prompt-card { margin-top: 4px; }
  .prompt-card.expanded {
    border-color: color-mix(in srgb, var(--tone) 29%, transparent);
    background: color-mix(in srgb, var(--tone) 4%, transparent);
  }
  .prompt-head, .preview-key.k, .prompt-actions {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .preview-key.k {
    background: transparent;
    text-align: start;
    min-width: 0;
    flex: 1;
    gap: 13px;
    min-height: 48px;
    padding-block: 4px;
    border-radius: var(--radius-8);
  }
  .caption { min-width: 0; overflow-wrap: anywhere; }
  .caption b { display: block; font-size: 14px; font-weight: 600; line-height: 1.4; }
  .caption span { display: block; font-size: 12px; color: var(--color-m1); margin-top: 2px; }
  .pages { position: relative; width: 35px; height: 35px; flex: none; color: var(--tone); }
  .pages::before, .pages > span {
    content: '';
    display: grid;
    place-items: center;
    position: absolute;
    top: 2px;
    left: 1px;
    width: 28px;
    height: 32px;
    border-radius: var(--radius-6);
    border: 1px solid color-mix(in srgb, var(--tone) 28%, transparent);
    background: color-mix(in srgb, var(--tone) 19%, var(--color-pop));
    transform: rotate(-12deg);
  }
  .pages > span {
    top: 3px;
    left: 6px;
    transform: rotate(6deg);
    background: linear-gradient(140deg, var(--color-pop), color-mix(in srgb, var(--tone) 10%, var(--color-pop)));
    box-shadow: 0 2px 3px color-mix(in srgb, var(--tone) 12%, transparent);
  }
  .pin-prompt[aria-pressed='true'] { color: var(--color-amber); }
  .pin-prompt[aria-pressed='false'] :global(.sol g) { fill: none; stroke: currentColor; stroke-width: 1.6; }
  .pin-prompt[aria-pressed='false'] :global(.st), .pin-prompt[aria-pressed='false'] :global(.px) { opacity: 0.65; }
  .prompt-body {
    margin: 6px 6px 10px 48px;
    font-size: 13px;
    line-height: 1.55;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
    -webkit-user-select: text;
  }
  mark {
    background: color-mix(in srgb, var(--tone) 9%, transparent);
    color: color-mix(in srgb, var(--tone) 74%, var(--color-tx));
    border-radius: var(--radius-4);
    padding: 1px 4px;
    box-decoration-break: clone;
    -webkit-box-decoration-break: clone;
  }
  .prompt-actions { justify-content: flex-end; padding: 0 6px 6px 0; flex-wrap: wrap; }
  .use-prompt.btn { background: var(--color-raise); box-shadow: inset 0 0 0 1px var(--color-line); }
  @media (hover: hover) {
    .prompt-actions .btn:hover, .prompt-card:not(.expanded):has(.preview-key:hover) { background: var(--color-hov); }
  }
  @container (max-width: 390px) {
    .prompt-card { padding-inline: 7px 2px; }
    .prompt-body { margin-inline: 4px 10px; }
    .preview-key.k { gap: 8px; }
  }
  :global([data-layout] .prompt-library) .prompt-head { gap: 0; }
  :global([data-layout] .prompt-library) .prompt-head :global(.ib) { width: 44px; height: 44px; }
  :global([data-layout] .prompt-library) .prompt-head :global(.ib)::after { inset: 0; }
  :global([data-layout] .prompt-library) .find-prompt input { font-size: 16px; }
  :global([data-layout] .prompt-library) .find-prompt { min-height: 42px; }
</style>
