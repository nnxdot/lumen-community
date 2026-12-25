<script lang="ts">
  import { useApp } from '../../state/context';
  import StateLabel from '../../ui/StateLabel.svelte';
  import { rowLabel } from '../../words';

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const label = $derived.by(() => {
    if (!s) return null;
    if (s.run === 'working') return { kind: 'working' as const, word: undefined };
    const l = rowLabel(s.attention.kind, { detail: s.attention.detail, tool: s.attention.tool, addon: s.attention.addon, run: s.run, done: s.done, helpers: s.waitingOn?.agents });
    return l ? { kind: l.kind, word: l.word } : null;
  });
</script>

{#if label}<StateLabel kind={label.kind} word={label.word} cls="r10st" />{/if}
