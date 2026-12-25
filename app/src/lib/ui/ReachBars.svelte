<script lang="ts">
  // How far one of a request's answers reaches (POLISH.md 29): three bars 3 px wide, 5, 8.5 and 12 px tall, at the top
  // right of its option. This time fills one in green, In this thread two in amber, Always in the project three in
  // red. Hidden from a screen reader: the option's own words say how far it reaches.
  import type { Scope } from '../protocol/types';
  import { SCOPE_REACH } from '../words';

  let { scope }: { scope: Scope } = $props();
  const n = $derived(SCOPE_REACH[scope] ?? 1);
</script>

<span class="sreach r{n}" aria-hidden="true"><i class:f={n >= 1}></i><i class:f={n >= 2}></i><i class:f={n >= 3}></i></span>
