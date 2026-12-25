<script lang="ts">
  // A count that needs you, in colour (POLISH.md 11): Needs you and Inbox in amber, Changed and Review in green.
  // A pill, 11 px, weight 600. Nav and rail counts cap at 99+ (pass the capped text); tabs show the full count.
  // 75: the number rolls to its new value when it changes on screen (Count).
  import Count from './Count.svelte';
  let { n, tone = 'need' }: { n: string | number; tone?: 'need' | 'chg' } = $props();
</script>

<span class="cpill {tone}"><Count text={String(n)} /></span>
