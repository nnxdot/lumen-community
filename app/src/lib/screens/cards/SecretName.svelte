<script lang="ts">
  // A secret's name ("STRIPE_RESTRICTED_SECRET_KEY…") in a title, free to break after each underscore rather than in
  // the middle of a word.
  let { name }: { name: string } = $props();
  const parts = $derived(name.split('_'));
</script>

<span class="sname">{#each parts as p, i (i)}{p}{#if i < parts.length - 1}_<wbr />{/if}{/each}</span>
