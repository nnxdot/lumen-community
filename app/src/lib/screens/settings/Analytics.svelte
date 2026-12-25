<script lang="ts">
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import './updates.css';

  const app = useApp();
  const reports = $derived(app.analytics);
</script>

{#if reports && !app.guest}
  <h4 class="hd">Privacy</h4>
  <div class="card uset">
    <button class="fl sw k" role="switch" aria-checked={reports.enabled} disabled={reports.busy} onclick={() => reports?.toggle()}>
      <span class="bx" class:on={reports.enabled}>{#if reports.enabled}<Icon name="check" size={10} />{/if}</span>
      <span class="swt">
        <b>Share crash and usage analytics</b>
        <span>Send the Lumen team crash and usage counts with the agent, provider, model and access level selected on this device. Off by default.</span>
      </span>
    </button>
    <details>
      <summary>What gets sent?</summary>
      <p>Reports group errors by type and code location. Counts cover sessions, new threads, sends and failures, previews and accepted suggestions. They include your operating system and Lumen build.</p>
      <p>Chats, files, logs, custom names and account IDs stay out of reports. Cloudflare processes the connection and keeps reports for three months. Turning this off clears unsent counts.</p>
    </details>
    {#if reports.error}<p role="alert">{reports.error}</p>{/if}
  </div>
{/if}

<style>
  details, [role="alert"] {
    padding: 0 14px 12px;
    font-size: 13px;
    color: var(--m1);
  }
  summary { cursor: pointer; color: var(--tx); }
  p { margin: 6px 0 0; line-height: 1.45; }
</style>
