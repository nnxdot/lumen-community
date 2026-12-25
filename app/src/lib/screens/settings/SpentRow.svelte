<script lang="ts">
  // Round 17 (lane compose): Settings → General, "Show what each reply used": the line of tokens and cost under each
  // reply in threads, side chats and bots (ui/SpentLine.svelte), on by default, kept on this device.
  import Icon from '../../ui/Icon.svelte';
  import { setSpentShown, spentPref } from '../../ui/spent-pref.svelte';
  import { W14S } from './words-r14-set';

  import { WSH } from './words-r23s-shell';

  /** Round 23 (Threads): a row of "Around a thread"'s card, in its words, no heading or card of its own. */
  let { bare = false }: { bare?: boolean } = $props();
  const W = W14S.spent;
</script>

{#if bare}
  <button class="fl sw k spentrow" role="switch" aria-checked={spentPref.on} onclick={() => setSpentShown(!spentPref.on)}>
    <span class="bx" class:on={spentPref.on}>{#if spentPref.on}<Icon name="check" size={10} />{/if}</span>
    <span class="swt"><b>{WSH.spentTitle}</b><span>{WSH.spentHelp}</span></span>
  </button>
{:else}
  <h4 class="hd">{W.head}</h4>
  <div class="card">
    <button class="fl sw k spentrow" role="switch" aria-checked={spentPref.on} onclick={() => setSpentShown(!spentPref.on)}>
      <Icon name="chart-no-axes-column" size={16} class="dim" />
      <span class="bx" class:on={spentPref.on}>{#if spentPref.on}<Icon name="check" size={10} />{/if}</span>
      <span class="swt"><b>{W.title}</b><span>{W.help}</span></span>
    </button>
  </div>
{/if}
