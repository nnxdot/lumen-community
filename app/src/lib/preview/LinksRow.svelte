<script lang="ts">
  // SHELL-38, in Settings → General after Appearance: Open links in Lumen. This device's own, so it shows without the
  // engine; on unless turned off. On, a link in a reply to a page on the agent's computer opens in the Preview beside
  // the thread (PANELS-23); off, every link opens in the browser.
  import Icon from '../ui/Icon.svelte';
  import { links, setLinksInLumen } from './links.svelte';
  import { WV } from '../words-preview';
  import GhLinksRow from '../screens/git/GhLinksRow.svelte';

  /** Round 23 (Settings → Threads): rows of "Around a thread"'s card, no heading or card of their own. */
  let { bare = false }: { bare?: boolean } = $props();
</script>

{#snippet rows()}
  <button class="fl sw k" role="switch" aria-checked={links.inLumen} onclick={() => setLinksInLumen(!links.inLumen)}>
    <span class="bx" class:on={links.inLumen}>{#if links.inLumen}<Icon name="check" size={10} />{/if}</span>
    <span class="swt"><b>{WV.openInLumen}</b><span>{WV.openInLumenHelp}</span></span>
  </button>
  <!-- Round 16 (lane ghlinks): GitHub links have their own choice. -->
  <GhLinksRow />
{/snippet}

{#if bare}{@render rows()}{:else}
  <h4 class="hd">{WV.links}</h4>
  <div class="card lnk">{@render rows()}</div>
{/if}

<style>
  /* As Notifications' switches (notify.css): the name over its help, at the card's own sizes. */
  .swt {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
    overflow-wrap: anywhere;
  }
  .swt b {
    font-weight: 500;
    color: var(--color-tx);
    font-size: 13px;
  }
  .swt span {
    color: var(--color-m1);
    font-size: 12.5px;
  }
</style>
