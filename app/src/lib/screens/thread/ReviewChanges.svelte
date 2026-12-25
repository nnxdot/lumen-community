<script lang="ts">
  import type { Change } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { W, n0, plural } from '../../words';

  let { id, change }: { id: string; change: Change } = $props();
  const app = useApp();
  const files = $derived(plural(change.files, 'file', 'files'));
</script>

<button class="review-changes k" data-tip={files} aria-label="{W.reviewChanges} · {files}, +{n0(change.add)} −{n0(change.del)}" onclick={() => app.toItem(id)}>
  <span class="files"><Icon name="files" size={13} />{n0(change.files)}</span>
  <span class="counts"><span class="ad">+{n0(change.add)}</span> <span class="rm">−{n0(change.del)}</span></span>
  <span class="action">{W.review}</span>
</button>

<style>
  .review-changes, .files, .counts {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    min-width: 0;
  }
  /* Set as the model's name beside it (12 px, 540, its 13 px icon) on no fill of its own. The key is 44 px tall for a
     finger and gives 12 px of that back above and below, so the row stays the model line's height. */
  .review-changes {
    margin-inline: auto 0;
    margin-block: -12px;
    padding: 0 6px;
    max-width: 100%;
    min-height: 44px;
    gap: 2px 9px;
    background: none;
    border: 0;
    border-radius: var(--radius-7);
    font-size: 12px;
    font-weight: 540;
    line-height: 20px;
    font-variant-numeric: tabular-nums;
    color: var(--color-m1);
    overflow-wrap: anywhere;
  }
  .review-changes:active { transform: none; }
  .files { gap: 4px; color: var(--color-m2); }
  .counts { gap: 5px; }
  .ad { color: color-mix(in srgb, var(--color-green) 88%, var(--color-tx)); }
  .rm { color: color-mix(in srgb, var(--color-red) 88%, var(--color-tx)); }
  .action { color: var(--color-acc-tx); }
  .files, .counts, .action { white-space: nowrap; }
  @media (hover: hover) {
    .review-changes { min-height: 20px; margin-block: 0; }
    .review-changes:hover .action { text-decoration: underline; text-underline-offset: 3px; }
  }
</style>
