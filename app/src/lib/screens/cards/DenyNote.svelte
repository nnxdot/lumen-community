<script lang="ts">
  // THREAD-07: Deny can say what to do instead (the current Lumen's "Or tell <agent> what to do instead…"). What is
  // typed stays with the thread (app.notes), so D, the Deny key and a phone's Deny all send it; Enter sends it, Esc
  // leaves the field. A plan's card uses the same field for its changes.
  import { useApp } from '../../state/context';

  let { id, placeholder, onSend }: { id: string; placeholder: string; onSend: () => void } = $props();
  const app = useApp();
  const value = $derived(app.notes.get(id) ?? '');
  let el: HTMLTextAreaElement | undefined = $state();
  // Grows with what is typed, to five lines, then scrolls.
  $effect(() => {
    void value;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${Math.min(el.scrollHeight, 5 * 20 + 18)}px`;
  });
</script>

<textarea
  bind:this={el}
  class="dnote"
  rows="1"
  {placeholder}
  aria-label={placeholder}
  {value}
  oninput={(e) => app.notes.set(id, (e.currentTarget as HTMLTextAreaElement).value)}
  onkeydown={(e) => {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      if (value.trim()) onSend();
    } else if (e.key === 'Escape') {
      e.stopPropagation();
      (e.currentTarget as HTMLTextAreaElement).blur();
    }
  }}
  enterkeyhint="send"
  autocomplete="off"
></textarea>
