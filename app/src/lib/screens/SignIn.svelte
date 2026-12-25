<script lang="ts">
  // An agent that cannot run because it is not signed in: the command that signs it in, to copy and run on the
  // computer, then Check again (agents.refresh). Other problems say what they are.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { W } from '../words';
  import { WW } from '../words-work';
  import { WS } from '../words-settings';

  let { agentId }: { agentId: string } = $props();
  const app = useApp();
  const a = $derived(app.agent(agentId));
  async function again() {
    try {
      await app.engine.agentsRefresh();
    } catch (e) {
      app.fail(e);
    }
  }
</script>

{#if a?.problem}
  <div class="signin" role="status">
    {#if a.problem === 'not-signed-in'}
      <p>{a.signIn ? WW.signInFirst(a.name) : WW.signInNoCmd(a.name)}</p>
      {#if a.signIn}
        <div class="cmd"><span class="cm wrap">{a.signIn}</span><button class="ib sm k" aria-label={WW.copyCommand} data-tip={WW.copyCommand} onclick={() => app.copy(a.signIn!)}><Icon name="copy" size={14} /></button></div>
      {/if}
    {:else}
      <p>{a.name}: {W.agentProblem(a.problem)}.</p>
    {/if}
    <!-- Round 26 (Sam's 18): the keys in one foot row, the main one last. -->
    <div class="signk">
      <!-- Settings → Agents, where every agent's state and its sign-in command are (the pop-up on a computer). -->
      <button class="lk k" onclick={() => app.openSettings('agents')}>{WS.inSettings}</button>
      <span class="sp"></span>
      <button class="btn out k" onclick={again}><Icon name="refresh-cw" size={14} />{WW.checkAgain}</button>
    </div>
  </div>
{/if}

<style>
  .signk {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
  }
  .signk .sp {
    flex: 1;
  }
  .signk > .lk {
    margin: 0;
    padding: 4px 0;
  }
</style>
