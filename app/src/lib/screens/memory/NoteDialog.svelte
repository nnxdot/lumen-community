<script lang="ts">
  // Add a note, change one, or change an agent's offer before saving it (MEMORY.md): one text of at most 2,000
  // characters, which may hold line breaks. Enter adds a line; the key saves.
  import Ask from '../Ask.svelte';
  import { MEMORY } from '../../memory-text';
  import { WM } from '../../words-memory';

  let { title, value = '', yes = WM.save, lead, onSave, onDone }: { title: string; value?: string; yes?: string; lead?: string; onSave: (text: string) => Promise<unknown> | unknown; onDone: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let text = $state(value);
  let busy = $state(false);
  const count = $derived([...text.trim()].length);
  const over = $derived(count > MEMORY.noteChars);
  let area: HTMLTextAreaElement | undefined = $state();
  $effect(() => {
    area?.focus();
    area?.setSelectionRange(text.length, text.length);
  });
  async function save() {
    if (!count || over) return;
    busy = true;
    try {
      // A failed save (null or false) keeps the dialog and what was written.
      const r = await onSave(text.trim());
      if (r !== false && r !== null) onDone();
    } finally {
      busy = false;
    }
  }
</script>

<Ask {title} text={lead} {yes} wide {busy} disabled={!count || over} why={over ? WM.tooLong : WM.needText} onYes={save} {onDone}>
  <div class="labrow"><label class="lab" for="mem-text">{WM.noteLabel}</label><span class="lab mcount" class:over>{WM.chars(count)}</span></div>
  <textarea id="mem-text" class="field area bidi" rows="4" bind:this={area} bind:value={text} placeholder={WM.placeholder} aria-describedby={over ? 'mem-over' : undefined}></textarea>
  {#if over}<p id="mem-over" class="mover" role="alert">{WM.over(count - MEMORY.noteChars)}</p>{/if}
</Ask>
