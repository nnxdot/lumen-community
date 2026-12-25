<script lang="ts">
  // The count of requests for a code on Settings' Account section (docs/ACCOUNT.md), while any wait.
  import { useApp } from '../../state/context';
  import { accountOf } from '../../account/account.svelte';
  import { WA } from '../../words-account';

  const app = useApp();
  const a = accountOf(app);
  // JOIN.md: a new phone's request to join that no device has answered counts too.
  const n = $derived((a.s?.asks ?? []).filter((x) => x.expiresAt > Date.now()).length + (a.s?.joins ?? []).filter((j) => j.state === 'asks' && j.expiresAt > Date.now()).length);
</script>

{#if n}<span class="cpill need" aria-label="{n} {WA.asksHead}">{n}</span>{/if}
