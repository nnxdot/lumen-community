<script lang="ts">
  // Round 26 (Sam's 17: "This should read a path not 'Where Lumen found it'"): an agent's Program row on its page. The
  // path Lumen runs: the one she chose, else the one it found (`agent.plan`'s `chosen` and `foundAt`, which the engine
  // already sends), with its end kept when it is long: the middle gives way, the whole path is in its tip, and a key
  // copies it. When Lumen found none it says so, and Choose… is beside it either way.
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import type { Agent, AgentInstance } from '../protocol/types';
  import { agentFix } from '../state/agent-jobs.svelte';
  import { useOn } from './on';
  import { WAV } from './words-agentsview';
  import { WR26S } from '../words-r26-settings';
  import { splitPath } from './program-path';

  let { agent: a, inst, computer, readOnly, onChoose }: { agent: Agent; inst?: AgentInstance; computer: string; readOnly: boolean; onChoose: () => void } = $props();
  const app = useApp();
  const on = useOn(app);
  let found = $state<{ path?: string; chosen: boolean } | null>(null);
  let failed = $state(false);
  const tilde = (p: string) => p.replace(/^\/(Users|home)\/[^/]+/, '~').replace(/^[A-Za-z]:\\Users\\[^\\]+/, '~');

  // Read when the page opens, again once a Choose… flow closes, and when the agent is installed or found again.
  $effect(() => {
    const id = a.id;
    void a.installed;
    if (agentFix.open) return;
    untrack(() => void read(id));
  });
  async function read(id: string) {
    try {
      const p = await on.call('agent.plan', { agentId: id });
      if (id !== a.id) return;
      found = { path: p.chosen ?? p.foundAt, chosen: !!p.chosen };
      failed = false;
    } catch {
      failed = true;
    }
  }
  const path = $derived(inst?.program ? tilde(inst.program) : found?.path ? tilde(found.path) : '');
  const parts = $derived(splitPath(path));
</script>

<div class="avp-r avp-prog">
  <span class="avp-l">{WAV.program}</span>
  {#if path}
    <span class="avp-val avp-pw">
      <span class="avp-path mono" data-tip={found?.chosen && !inst?.program ? WR26S.chosenTip(path) : path}><span class="avp-ph">{parts.head}</span><span class="avp-pt">{parts.tail}</span></span>
      <button class="ib sm k avp-copy" aria-label={WR26S.copyPath} data-tip={WR26S.copyPath} onclick={() => (app.copy(path), app.say(WR26S.pathCopied))}><Icon name="copy" size={14} /></button>
    </span>
  {:else}
    <span class="avp-val quiet ell">{failed ? WR26S.unread : found ? WR26S.noneFound(computer) : WR26S.looking}</span>
  {/if}
  {#if !readOnly}<button class="lk k" onclick={onChoose}>{WAV.choose_}</button>{/if}
</div>
