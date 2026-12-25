<script lang="ts">
  // Go to File (PANELS-05): Ctrl P (⌘P on a Mac), or the Files panel's search key. Type part of a file's name: the
  // engine's own ranking of the thread's folder (the name first, then the path, then its letters in order), with the
  // files opened lately put first; ↑ ↓ choose, Enter opens it in the Files panel, alone. On a phone it asks the
  // computer as you type, and opens the file on the Files page.
  import { Dialog } from 'bits-ui';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import { fs, openFiles } from './open.svelte';
  import { baseName, dirOf, isMarkdown, isPicture, recent } from './files.svelte';
  import { WF } from './words-files';

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const scope = $derived(s?.projectId ?? id);
  let q = $state('');
  let found = $state.raw<string[]>([]);
  let at = $state(0);
  let seq = 0;
  let asked = $state(false);
  const mine = $derived(recent(scope));
  // What the box lists: the files opened lately that match, then the engine's, each once.
  const list = $derived.by(() => {
    const query = q.trim().toLowerCase();
    const near = mine.filter((p) => !query || p.toLowerCase().includes(query) || baseName(p).toLowerCase().startsWith(query));
    const rest = found.filter((p) => !near.includes(p));
    return [...near.map((p) => ({ p, recent: true })), ...rest.map((p) => ({ p, recent: false }))].slice(0, 50);
  });
  async function search() {
    const n = ++seq;
    try {
      const r = await app.engine.call('files.search', { threadId: id, query: q.trim(), limit: 50 });
      if (n === seq) {
        found = r.paths;
        asked = true;
        at = 0;
      }
    } catch {
      if (n === seq) found = [];
    }
  }
  $effect(() => {
    void q;
    void search();
  });
  let open = $state(true);
  function close() {
    open = false;
    fs.goto = false;
  }
  function go(p: string | undefined) {
    if (!p) return;
    close();
    openFiles(app, id, p);
  }
  let box: HTMLElement | undefined = $state();
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      at = Math.max(0, Math.min(list.length - 1, at + (e.key === 'ArrowDown' ? 1 : -1)));
      queueMicrotask(() => box?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' }));
    } else if (e.key === 'Enter') {
      e.preventDefault();
      go(list[at]?.p);
    }
  }
  const icon = (p: string) => (isPicture(p) ? 'image' : isMarkdown(p) ? 'file-text' : 'file');
  const touch = $derived(app.layout !== 'computer');
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && close()}>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim" />
    <Dialog.Content class="fsgo{touch ? ' touch' : ''}" aria-describedby={undefined}>
      <Dialog.Title class="sr">{WF.goTo}</Dialog.Title>
      <div class="fsgoq">
        <Icon name="search" size={touch ? 18 : 16} />
        <!-- svelte-ignore a11y_autofocus -->
        <input
          bind:value={q}
          autofocus
          placeholder={WF.goToHint}
          aria-label={WF.goTo}
          role="combobox"
          aria-expanded="true"
          aria-controls="fsgo-list"
          aria-activedescendant={list[at] ? `fsgo-${at}` : undefined}
          spellcheck="false"
          autocomplete="off"
          autocapitalize="off"
          enterkeyhint="go"
          onkeydown={key}
        />
        {#if !touch}<Kbd k="Esc" />{:else}<button class="lk k" onclick={close}>{WF.cancel}</button>{/if}
      </div>
      <div class="fsgol" id="fsgo-list" role="listbox" aria-label={WF.goTo} bind:this={box}>
        {#each list as it, i (it.p)}
          {#if i === 0 && it.recent}<div class="fsgoh">{WF.goToRecent}</div>{/if}
          {#if !it.recent && (i === 0 || list[i - 1].recent)}<div class="fsgoh">{q.trim() ? WF.files : WF.goToFirst}</div>{/if}
          <button id="fsgo-{i}" class="fsgor k" role="option" aria-selected={i === at} onpointermove={() => (at = i)} onclick={() => go(it.p)}>
            <Icon name={icon(it.p)} size={15} /><span class="nm ell bidi">{baseName(it.p)}</span><span class="d ell mono bidi">{dirOf(it.p)}</span>
          </button>
        {:else}
          {#if asked}<p class="fswait">{q.trim() ? WF.goToNone(q.trim()) : WF.empty}</p>{/if}
        {/each}
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
