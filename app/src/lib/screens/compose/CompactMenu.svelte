<script lang="ts">
  import { Popover } from 'bits-ui';
  import Icon from '../../ui/Icon.svelte';
  import { WSP } from '../../words-speed';
  import { useApp } from '../../state/context';
  import ContextControls from './ContextControls.svelte';
  import { compactSize } from './context-controls';

  let { id, agent, keep, mobile = false }: { keep?: () => void; mobile?: boolean; id: string; agent: string } = $props();
  const app = useApp();
  const shell = $derived(app.shells.get(id));
  const size = $derived(shell ? compactSize(shell) : 0);
  const share = $derived(shell?.context && size > 0 ? Math.min(1, shell.context.used / size) : null);
  const pct = $derived(share === null ? null : Math.round(100 * share));
  const label = $derived('Compact context' + (pct === null ? '' : ', ' + pct + '% used'));
  const active = $derived(shell?.run === 'working' && shell.compacting);
  let open = $state(false);
</script>

<Popover.Root bind:open>
  <Popover.Trigger class="compact-key k" aria-label={active ? WSP.compacting : label} aria-busy={active || undefined} data-tip={open ? undefined : active ? WSP.compacting : label}>
    {#if active}
      <Icon name="loader-circle" size={17} class="spin" />
    {:else}
      <svg width="17" height="17" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="m6 3 4 4 4-4M3 10h14m-11 7 4-4 4 4"/>
      </svg>
    {/if}
    {#if mobile}Compact{:else if pct !== null}<span class="num">{pct}%</span>{/if}
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content class="pop compact-pop" side="top" align="end" sideOffset={8} collisionPadding={10} aria-label="Agent context">
      <div class="body">
        <div class="head"><b>{shell?.context && size < shell.context.size ? 'Compaction window' : 'Context'}</b>{#if pct !== null}<span class="num">{pct}% used</span>{/if}</div>
        {#if shell?.context && share !== null && pct !== null}
          <div class="track" role="meter" aria-label="Context used" aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct}>
            <div style:width={share * 100 + '%'}></div>
          </div>
          <div class="num count">{shell.context.used.toLocaleString()} of {size.toLocaleString()} tokens</div>
        {/if}
        {#if keep}<p class="idle">The prompt cache may have expired. Keep the current context or spend tokens to compact it.</p>{/if}
        <ContextControls {id} {agent} mode="compact" {keep} close={() => open = false} />
      </div>
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>

<style>
  :global(.comp .compact-key) {
    margin-inline-start: auto;
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 0 8px;
    height: 30px;
    border-radius: var(--radius-pill);
    font-size: 12px;
    color: var(--color-tx);
    background: var(--color-key-soft);
  }
  :global(.comp .compact-key:is(:hover, [aria-expanded="true"])) {
    background: var(--color-acc-pale);
    color: var(--color-acc-tx);
  }
  :global(.comp.ftb.inrow .cend.withCompact) {
    position: relative;
    padding-top: 40px;
    min-width: 84px;
    justify-content: flex-end;
  }
  :global(.comp .cend.withCompact .compact-key) {
    position: absolute;
    inset: 0 0 auto auto;
    min-width: 84px;
    height: 32px;
    padding: 0 6px;
    gap: 4px;
    font-size: 13px;
    font-weight: 600;
    color: var(--color-acc-tx);
    background: var(--color-acc-pale);
  }
  :global(.comp .cend.withCompact .compact-key::after) {
    content: '';
    position: absolute;
    inset: -6px 0;
  }
  :global(.pop.compact-pop) { width: min(278px, 100vw - 20px); max-height: var(--bits-popover-content-available-height); overflow-y: auto; padding: 0; }
  .body { padding: 15px; font-size: 13px; color: var(--color-tx); }
  .head { display: flex; align-items: center; justify-content: space-between; }
  .head b { font-size: 14px; }
  .head span { color: var(--color-acc-tx); }
  .track { margin-block: 12px 7px; height: 6px; background: var(--color-rule); border-radius: var(--radius-pill); overflow: hidden; }
  .track div { height: 100%; background: var(--color-acc); border-radius: inherit; }
  .idle { margin-top: 9px; color: var(--color-m1); line-height: 1.4; }
  .count { font-size: 12px; color: var(--color-m1); }
</style>
