<script lang="ts">
  // Same canvas and palette as the recap illustration in FreshStrip.
  let { kind }: { kind: 'memory' | 'edit' | 'discord' | 'report' } = $props();
</script>

<svg aria-hidden="true" viewBox="0 0 44 40" fill="none" stroke-linecap="round" stroke-linejoin="round">
  {#if kind === 'memory'}
    <g transform="rotate(-10 21 20)">
      <rect x="8" y="5" width="26" height="31" rx="4" fill="var(--color-acc)" />
      <path d="M13 6v24" stroke="var(--color-acc-on)" stroke-opacity=".4" stroke-width="1.5" />
      <path d="M33 30H12a2 2 0 0 0 0 4h21" fill="var(--color-acc-on)" />
      <path d="M18 13h10m-10 4h6" stroke="var(--color-acc-on)" stroke-width="2" />
      <path d="M22 27h6v12l-3-2-3 2Z" fill="var(--color-amber)" stroke="var(--color-raise)" />
    </g>
  {:else if kind === 'report'}
    <path d="M10 29q6 9 13 3t10 2" stroke="currentColor" stroke-dasharray="2 3" stroke-width="1.8"/>
    <path d="m3 12 29-7-7 25-9-10-5 5-1-8Z" fill="currentColor" stroke="currentColor" stroke-width="2"/>
    <path d="M10 17 29 7 16 20l-5 5Z" fill="var(--color-raise)"/>
  {:else if kind === 'edit'}
    <g transform="rotate(-9 17 20)">
      <rect x="5" y="6" width="24" height="29" rx="4" fill="var(--color-acc)" />
      <path d="M11 14h12m-12 5h8m-8 5h4" stroke="var(--color-acc-on)" stroke-width="2"/>
    </g>
    <g transform="rotate(38 30 22)" stroke="var(--color-raise)" stroke-width="1.6">
      <path d="M26 12q0-4 4-4t4 4v18l-4 7-4-7Z" fill="var(--color-amber)"/>
      <path d="M26 15h8m-8 15h8"/>
    </g>
  {:else}
    <path d="M11 10h21q7 0 7 7v8q0 6-5 7l1 6-11-6H11Z" fill="currentColor" opacity=".25"/>
    <g transform="rotate(-8 19 18)">
      <path d="M3 13q0-8 8-8h15q8 0 8 8v8q0 8-8 8H15l-9 6 1-7q-4-2-4-7Z" fill="currentColor" />
      <path fill="var(--color-raise)" d="M8 21q0-6 3-10l5-1 .5 1.5h4L21 10l5 1q3 4 3 10-2 2-5.5 3l-1.3-2 2-1.4q-5.7 2.4-11.4 0l2 1.4-1.3 2Q10 23 8 21Z"/>
      <ellipse cx="14.8" cy="17" rx="1.9" ry="2.3" fill="currentColor"/>
      <ellipse cx="22.2" cy="17" rx="1.9" ry="2.3" fill="currentColor"/>
    </g>
  {/if}
  {#if kind !== 'edit'}
    <path d="M35 1Q36 8 43 9Q36 10 35 17Q34 10 27 9Q34 8 35 1Z" fill="var(--color-amber)" stroke="var(--color-raise)" stroke-width="1.5"/>
  {/if}
  {#if kind !== 'discord'}
    <path d="M6 24q.5 5 6 6-5.5.5-6 6-.5-5.5-6-6 5.5-1 6-6Z" fill="currentColor" stroke="var(--color-raise)" />
  {/if}
</svg>

<style>
  svg { width: 100%; display: block; }
</style>
