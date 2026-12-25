<script lang="ts">
  let { mode }: { mode: 'account' | 'signin' | 'acp' | 'custom' } = $props();
</script>

<svg aria-hidden="true" viewBox="0 0 120 80" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2.4">
  <path fill="var(--color-acc-pale)" stroke="none" d="M17 50C4 22 29 6 55 14S97 4 106 26S91 71 60 67S29 74 17 50Z"/>
  <path d="M19 20v8m-4-4h8m70 39h6m-3-3v6"/>
  <path fill="var(--color-amberline)" stroke="none" d="M95 5q1 11 11 12-10 1-11 12-1-11-11-12Q94 16 95 5M23 47q1 7 7 8-6 1-7 8-1-7-7-8 6-1 7-8"/>
  {#if mode === 'account'}
    {#each [-12,9] as turn,i}
      <g transform={'translate('+(31+12*i)+' '+(14+12*i)+') rotate('+turn+' 23 17)'}>
        <rect width="46" height="34" rx="6" fill={i ? 'var(--color-raise)' : 'var(--color-acc-pale)'}/>
        <circle cx="14" cy="13" r="4"/>
        <path d="M7 24q7-12 14 0m6-11h11m-11 7h7"/>
      </g>
    {/each}
  {:else if mode === 'signin'}
    <g transform="rotate(-7 58 40)">
      <rect x="29" y="14" width="55" height="45" rx="7" fill="var(--color-raise)" />
      <path d="M30 25h53M36 20h1m5 0h1M40 42l5 5 10-12" />
      <path d="M67 43V36a8 8 0 0 1 16 0v7" />
      <rect x="62" y="42" width="26" height="22" rx="5" fill="var(--color-amberline)" />
      <path d="M75 51v5" stroke-width="4"/>
    </g>
  {:else if mode === 'acp'}
    <g transform="rotate(-22 60 40)">
      <path d="M23 41h14m45 0h16m-36-4h10m-10 8h10"/>
      <path d="M37 31h15v20H37q-9-10 0-20ZM72 31h10q9 10 0 20H72Z" fill="var(--color-raise)"/>
      <path d="M53 36h7m-7 9h7M61 20v6m-8-4 2 4m14-4-2 4m-6 30v5"/>
    </g>
  {:else}
    <g transform="rotate(-6 60 40)">
      <rect x="32" y="18" width="56" height="43" rx="7" fill="var(--color-raise)"/>
      <path d="M32 29h56M40 24h1m5 0h1M45 38l7 6-7 6m13 0h12"/>
    </g>
  {/if}
</svg>
<style>
  svg { color:var(--color-acc-tx); width:clamp(68px,22%,106px); flex:none; }
</style>
