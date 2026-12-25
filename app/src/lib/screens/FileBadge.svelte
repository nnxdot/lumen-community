<script lang="ts">
  // What a file in a review is (POLISH.md 14): an 18 px letter badge, A green, M amber, D red, R blue, its name for a
  // screen reader and its tooltip.
  import type { FileStatus } from '../protocol/types';
  import { FILE_STATUS } from '../words-review';

  let { status }: { status: FileStatus } = $props();
  const s = $derived(FILE_STATUS[status] ?? FILE_STATUS.modified);
</script>

<span class="fst st-{status}" role="img" aria-label={s[1]} data-tip={s[1]}>{s[0]}</span>
