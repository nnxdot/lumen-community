<script lang="ts">
  import Icon from '../../ui/Icon.svelte';
  import { PANE_ICON, type Pane } from './settings-groups';

  let { pane }: { pane: Pane | "team" | "organization" | "integrations" | "policies" | "audit" } = $props();
</script>

<!-- A small, decorative section marker. The page heading already names the section. -->
<div class="section-art" aria-hidden="true">
  <svg viewBox="0 0 160 68" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round">
    <path fill="var(--color-acc-pale)" stroke="none" d="M25 45C14 21 54 3 76 9S124 4 134 31S100 63 69 60S32 61 25 45Z"/>
    <path fill="var(--color-amberline)" stroke="none" d="M117 3Q118 14 127 15Q118 16 117 27Q116 16 107 15Q116 14 117 3ZM31 34Q32 41 38 42Q32 43 31 50Q30 43 24 42Q30 41 31 34Z"/>
    <path d="M44 14v8m-4-4h8m73 30h6m-3-3v6"/>
    <circle cx="135" cy="35" r="2" fill="currentColor" stroke="none"/>
    {#if pane === 'team'}
      <g transform="rotate(-10 66 32)">
        <path fill="var(--color-raise)" d="M45 12h36q7 0 7 7v17q0 7-7 7H64L52 53V43h-7q-7 0-7-7V19q0-7 7-7Z"/>
        <path d="M48 23h28M48 32h16"/>
      </g>
      <g transform="rotate(9 99 41)">
        <path fill="var(--color-amberline)" d="M81 26h32q7 0 7 7v12q0 7-7 7h-3v8l-11-8H81q-7 0-7-7V33q0-7 7-7Z"/>
        <path d="M87 39h.1m10 0h.1m10 0h.1" stroke-width="5"/>
      </g>
      <path d="m94 14 3-6m3 10 6-3"/>
    {:else if pane === 'organization'}
      <g transform="rotate(-6 79 35)">
        <path fill="var(--color-raise)" d="M42 53V25h23V11h27v18h21v24Z"/>
        <path d="M65 25v28m27-24v24m-42-19h6m-6 9h6m18-22h9m-9 9h9m-9 23V40h9v13m16-15h6m-6 7h6M34 53h86"/>
        <path d="M78 11V2l12 4-12 4" fill="var(--color-amberline)"/>
      </g>
      <circle cx="111" cy="47" r="12" fill="var(--color-amberline)"/><path d="m106 47 4 4 7-8"/>
    {:else if pane === 'integrations'}
      <g transform="rotate(-16 80 34)"><path d="M34 31c8-14 11 3 21 3m49 0c10 0 12 16 19 4"/><path fill="var(--color-raise)" d="M74 21H64a13 13 0 0 0 0 26h10Z"/><path d="M66 30h13m-13 8h13"/><path fill="var(--color-amberline)" d="M86 21h9a13 13 0 0 1 0 26h-9Z"/><path d="M92 27v14m6-9v4"/></g><path d="m72 12-3-5m12 6 2-6m8 48 2 4m-12-2-3 4"/>
    {:else if pane === 'policies'}
      <g transform="rotate(-8 75 31)"><rect x="47" y="14" width="51" height="37" rx="6" fill="var(--color-raise)"/><path d="M54 25h36M54 39h36"/><circle cx="65" cy="25" r="4" fill="var(--color-amberline)"/><circle cx="76" cy="39" r="4" fill="var(--color-acc-pale)"/></g><g transform="rotate(10 99 43)"><path d="M99 24q9 6 16 6 0 21-16 28-16-7-16-28 8 0 16-6Z" fill="var(--color-amberline)"/><path d="m92 40 5 5 9-10" stroke-width="3"/></g>
    {:else if pane === 'audit'}
      <g transform="rotate(-10 74 34)"><rect x="52" y="10" width="42" height="46" rx="5" fill="var(--color-raise)"/><path d="M60 22h22M60 30h13m-13 8h14m-14 8h9M62 7v6m11-6v6m11-6v6"/></g><path d="m101 45 12 12" stroke-width="8"/><path d="m102 46 11 11" stroke="var(--color-amberline)" stroke-width="4"/><circle cx="92" cy="36" r="14" fill="var(--color-acc-pale)"/><path d="M85 36a7 7 0 0 1 7-7" stroke="var(--color-raise)" stroke-width="4"/>
    {:else if pane === 'profile'}
      <g transform="rotate(-7 80 34)">
        <rect x="48" y="12" width="64" height="45" rx="7" fill="var(--color-raise)"/>
        <path d="M84 28h17M84 35h12M84 42h8"/>
        <circle cx="66" cy="29" r="6" fill="var(--color-acc-pale)"/>
        <path d="M55 46q11-19 22 0" fill="var(--color-acc-pale)"/>
      </g>
    {:else if pane === 'about'}
      <rect x="56" y="11" width="48" height="46" rx="12" fill="var(--color-raise)"/>
      <path d="M69 24v20h16m-7-22v13h13" stroke-width="5"/>
      <circle cx="92" cy="22" r="4" fill="var(--color-acc)" stroke="none"/>
    {:else if pane === 'devices'}
      <rect x="52" y="13" width="54" height="37" rx="6" fill="var(--color-raise)"/>
      <path d="M53 41h52M73 50l-2 6m14-6 2 6m-21 0h26"/>
      <path d="m69 26 5 4-5 4m10 0h7"/>
      <rect x="94" y="29" width="17" height="28" rx="4" fill="var(--color-acc-pale)"/>
      <path d="M101 52h3"/>
    {:else if pane === 'appearance'}
      <path fill="var(--color-raise)" d="M83 10C46 10 47 56 79 56C97 56 70 38 91 39C114 42 109 10 83 10Z"/>
      <g stroke="none">
        <circle cx="68" cy="38" r="4" fill="var(--color-acc)"/>
        <circle cx="71" cy="26" r="4" fill="var(--color-blue)"/>
        <circle cx="82" cy="20" r="4" fill="var(--color-bot)"/>
        <circle cx="94" cy="25" r="4" fill="var(--color-amberline)"/>
      </g>
    {:else if pane === 'notifications'}
      <g transform="rotate(9 80 36)">
        <path d="M76 18v-3a4 4 0 0 1 8 0v3M73 49a7 7 0 0 0 14 0" fill="var(--color-amberline)"/>
        <path d="M80 17q-16 0-16 19l-5 8q-2 5 4 5h34q6 0 4-5l-5-8q0-19-16-19Z" fill="var(--color-raise)"/>
        <path d="M53 32q0-9 6-14m48 14q0-9-6-14M70 33q0-6 5-9"/>
      </g>
    {/if}
  </svg>
  {#if pane !== 'team' && pane !== 'organization' && pane !== 'integrations' && pane !== 'policies' && pane !== 'audit' && pane !== 'profile' && pane !== 'about' && pane !== 'devices' && pane !== 'appearance' && pane !== 'notifications'}
    <Icon name={PANE_ICON[pane]} size={35} />
  {/if}
</div>

<style>
  .section-art { display: grid; place-items: center; margin: 0 auto 10px; color: var(--color-acc-tx); pointer-events: none; }
  .section-art > * { grid-area: 1 / 1; }
  .section-art > svg { width: min(146px, 100%); }
  .section-art :global(.ic) { grid-area: 1 / 1; }
  @media (max-height: 560px) {
    .section-art { margin-bottom: 4px; }
    .section-art > svg { width: 102px; }
    .section-art :global(.ic) { transform: scale(.75); }
  }
</style>
