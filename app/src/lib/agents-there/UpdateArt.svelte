<script lang="ts">
  // The launcher uses the same little rocket as the illustration in its panel.
  let { small = false }: { small?: boolean } = $props();
</script>

<svg aria-hidden="true" width={small ? 21 : 108} height={small ? 21 : 66}
  viewBox={small ? '32 1 57 58' : '0 0 120 74'} stroke="currentColor" fill="none"
  stroke-width={small ? 3.6 : 2} stroke-linejoin="round" stroke-linecap="round">
  {#if !small}
    <path fill="var(--color-acc-pale)" stroke="none" d="M11 48C0 19 40 12 64 14S109 8 108 38Q108 67 54 65T11 48Z"/>
    <path d="M20 48c-1-6 7-10 12-7M80 51c3-10 16-12 21-4M13 57h28m41 3h30m-88 5h23" opacity=".5"/>
    <path fill="var(--color-amberline)" stroke="none" d="M24 11q1 9 9 10-8 1-9 10-1-9-9-10 8-1 9-10M99 15q1 7 7 8-6 1-7 8-1-7-7-8 6-1 7-8"/>
    <path d="M45 9v6m-3-3h6M79 39v5m-2.5-2.5h5"/>
  {/if}
  <g transform="translate(60 30) rotate(36)">
    <path d="M-8 1Q-19 6-17 21L-5 14M8 1Q19 6 17 21L5 14" fill="var(--color-acc)"/>
    <path d="M-5 18Q-9 25 0 35Q9 25 5 18Z" fill="var(--color-amberline)" stroke="var(--color-syn-str)"/>
    <path d="M0-28Q-16-14-8 14H8Q16-14 0-28Z" fill="var(--color-pop)"/>
    <path d="M0-28Q-5-23-7-17H7Q5-23 0-28Z" fill="var(--color-acc)"/>
    <circle cy="-5" r="5" fill="var(--color-acc-pale)"/>
    {#if !small}<path d="M-1-7h1M-7 9H7M-12 26v9m23-9v11"/>{/if}
  </g>
</svg>

<style>
  svg { display:block; color:var(--color-acc-tx); flex:none; }
</style>
