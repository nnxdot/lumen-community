<script lang="ts">
  let { compact = false }: { compact?: boolean } = $props();
</script>
<svg class:compact aria-hidden="true" viewBox="0 0 210 108" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round">
  <path fill="var(--color-acc-pale)" stroke="none" d="M25 75C6 27 77 33 86 20S196 2 184 48Q173 74 189 78Q174 103 116 91C63 86 42 106 25 75Z"/>
  <path d="M16 80Q54 86 62 64C73 36 33 53 57 70Q78 84 99 56" stroke-dasharray="3 6"/>
  <path d="m80 40 81-24-36 66-18-24-6 14-4-21Z" fill="var(--color-raise)"/>
  <path d="m97 51 64-35-54 42-6 14Z" fill="var(--color-acc-ln,var(--color-acc-pale))"/>
  <path d="m106 58 13 16-18-2Z" fill="currentColor"/>
  <path d="m107 58 18 24 36-66Z" fill="var(--color-raise)"/>
  <path d="M43 19v14m-7-7h14m114 44v13m-6-6h12" stroke="var(--color-amberline)"/>
  <circle cx="188" cy="37" r="3"/>
  <path d="m137 82 6-10m-44 17 6-9m68-63 7-4"/>
</svg>
<style>
  svg {display:block; width:min(180px,65%); color:var(--color-acc-tx); margin:auto}
  .compact {width:80px; margin:0; flex:none}
  @media (max-height:560px) {svg {width:96px}}
</style>
