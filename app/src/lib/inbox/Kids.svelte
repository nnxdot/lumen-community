<script lang="ts">
  // Only the open thread has a live side list. Other threads retain their shell's compact count.
  import { helperGroup } from './helper-group';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import StateLabel from '../ui/StateLabel.svelte';
  import { WR27L } from '../words-r27-lists';
  import { helperCount, sideHelpers, sideStore } from './grouping.svelte';
  import type * as P from '../protocol/types';
  import './grouping.css';

  let { owner, phone = false }: { owner: string; phone?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(owner));
  // On a phone the list never shows a thread open beside it; on the Fold the chosen row is the open thread.
  const open = $derived(app.sel === owner && !app.newOpen && app.layout !== 'phone');
  const kids = $derived(open ? sideHelpers(app, owner) : []);
  const n = $derived(helperCount(s));
  const group = $derived(helperGroup(kids));
  let browsing = $state(false);
  let summary = $state<HTMLButtonElement>();
  function dismiss() {
    browsing = false;
    summary?.focus({ preventScroll: true });
  }
  function show(k: P.ThreadShell) {
    browsing = false;
    void sideStore.m?.showSide(owner, k.id);
  }
  const openOwner = () => (phone ? app.openRow(owner) : app.select(owner, 'thread'));
</script>

{#if kids.length}
  <div class="r27kids" role="group" aria-label={WR27L.helpersOf(s?.title ?? '')}>
    {#each group.visible as { helper: k, kind } (k.id)}
      <button class="r27kid k" data-id={k.id} onclick={() => show(k)}><AgentPic agentId={k.agentId} size={14} /><span class="r27kt bidi">{k.title}</span><span class="r27ks"><StateLabel {kind} /></span></button>
    {/each}
    {#if group.visible.length < kids.length}
      <button bind:this={summary} class="r27kid k helper-summary" aria-haspopup="dialog" aria-expanded={browsing} onclick={() => browsing = true}>
        <span class="totals">
          <b>{WR27L.allHelpers(kids.length)}</b>
          {#each group.counts as { kind, count }}
            <span>· {count} {WR27L.helperState[kind]}</span>
          {/each}
        </span>
        <Icon name="chevron-right" size={14} />
      </button>
    {/if}
  </div>
  {#if browsing}
    {#await import('./HelperList.svelte') then { default: HelperList }}
      <HelperList rows={group.all} {show} close={dismiss} />
    {/await}
  {/if}
{:else if n}
  <button class="r27kfold k" data-owner={owner} onclick={openOwner}><Icon name="chevron-right" size={phone ? 14 : 13} />{WR27L.helpersWorking(n)}</button>
{/if}
