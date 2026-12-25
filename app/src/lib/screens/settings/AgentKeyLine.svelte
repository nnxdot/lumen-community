<script lang="ts">
  // r13-agents (Sam's item 16): an agent signed in with an API key says so under its name, and where the key is (its
  // own environment values, or this computer's environment), by the variable's name; never the key.
  import type { Agent } from '../../protocol/types';
  import Icon from '../../ui/Icon.svelte';
  import { WAE } from './words-agent-env';
  import './agent-env.css';
  import './icons-agent-env';

  let { agent: a }: { agent: Agent } = $props();
  const key = $derived(a.installed && !a.checking && a.problem !== 'not-signed-in' ? a.apiKey : undefined);
</script>

{#if key}
  <p class="akey" data-agent-key={a.id}><Icon name="s-key" size={13} /><span class="akw">{WAE.withKey}</span><span class="akn">{key.own ? WAE.keyOwn(key.name) : WAE.keyComputer(key.name)}</span></p>
{/if}
