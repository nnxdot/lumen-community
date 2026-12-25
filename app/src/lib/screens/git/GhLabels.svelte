<script lang="ts">
  // Round 17 (github): an issue's or a pull request's labels as GitHub colours them: each its own colour as a dot and
  // a quiet tint, its name in the page's ink (so it reads at 4.5:1 whatever colour the label is).
  import type { GhLabel } from '../../protocol/types-github';
  let { tags, names = [] }: { tags?: GhLabel[]; names?: string[] } = $props();
  const all = $derived(tags?.length ? tags : names.map((name) => ({ name, color: '' })));
  const hex = (c?: string) => (c && /^[0-9a-f]{6}$/i.test(c) ? `#${c}` : null);
</script>

{#if all.length}<span class="glabels">{#each all as l (l.name)}<span class="glab" style:--lab={hex(l.color)}><span class="gldot" aria-hidden="true"></span><span class="ell">{l.name}</span></span>{/each}</span>{/if}
