<script lang="ts">
  // Round 10 (lane r10-thread): Allow and an arrow that opens how far it may reach. Round 14 (lane solar, Sam's pick E,
  // r14-allow/e-icon-keys-*.png): Allow a solid round pill with Solar's check-circle, the arrow its own 40 px round soft
  // key 10 px from it, no key caps (A is in Allow's tooltip and name). The words allow as far as they say; the arrow
  // opens: This time, In this thread, Always in <project>, each with its
  // three bars and a tick on the one chosen, then More ways to allow… Choosing a reach allows nothing: the words follow
  // it, and the click or A allows. Bits UI's menu: the arrows move, Enter chooses, Esc closes; it opens under the key,
  // or over it where there is no room below, and never past the window.
  import { DropdownMenu } from 'bits-ui';
  import type { RequestPending, Scope } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import ReachBars from '../../ui/ReachBars.svelte';
  import { byKey } from '../../ui/input';
  import { W } from '../../words';
  import { WT10 } from './words-r10';
  import { freshReach, reachOf, reachesOf, setReach } from './req';
  import { WRC } from '../../tools/words-reach-computers';
  import { approvalScope } from './approval';

  let { id, pd, label, onMore }: { id: string; pd: RequestPending; label: string; onMore: () => void } = $props();
  const app = useApp();
  const keyboard = $derived(app.layout === 'computer');
  const s = $derived(app.shells.get(id));
  const project = $derived(app.project(s?.projectId));
  const sc = $derived(reachOf(app, id, pd));
  const reaches = $derived(reachesOf(pd));
  // r22-reach: a reach request has no "More ways to allow" (its level is named in the request).
  const full = $derived(s?.access !== 'fullAccess' && !pd.reach);
  // The arrow is there while there is something to choose: another reach, or More ways to allow.
  const arrow = $derived(reaches.length > 1 || full);
  const words = (x: Scope): readonly string[] => {
    const r = pd.reach;
    if (r) {
      const agent = r.agentName ?? r.agentId ?? '';
      if (x === 'thread') return WRC.scope.thread(r.computer);
      if (x === 'computer') return WRC.scope.computer(r.computer);
      if (x === 'read') return WRC.scope.read();
      return WRC.scope.once(agent, r.computer, r.action);
    }
    const label = x === 'project' ? W.scope.project(project?.name)[0] : x === 'thread' ? W.scope.thread[0] : W.scope.once[0];
    return [label, approvalScope(pd, x, project?.name)];
  };
  $effect(() => {
    freshReach(app, id, pd);
  });
  let open = $state(false);
  // The menu hangs from the whole key, both segments, as drawn (allow-menu.png).
  let split: HTMLElement | undefined = $state();
</script>

<div class="r10split" class:solo={!arrow} bind:this={split}>
  <button class="r10allow k" aria-label={keyboard ? WT10.withKey(label, 'Ctrl+Shift+A') : label} aria-keyshortcuts={keyboard ? 'Control+Shift+A' : undefined} data-tip={keyboard ? label + '|Ctrl+Shift+A' : undefined} onclick={() => app.allow(sc)}><Icon name="circle-check" size={18} />{label}</button>
  {#if arrow}
    <DropdownMenu.Root bind:open>
      <DropdownMenu.Trigger class="r10arrow k" aria-label={WT10.allowMenu} data-tip={open ? undefined : WT10.allowMenu}><Icon name="chevron-down" size={16} /></DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content class={byKey() ? 'pop still r10menu' : 'pop r10menu'} side="bottom" align="start" sideOffset={6} collisionPadding={8} customAnchor={split ?? null} loop>
          <DropdownMenu.RadioGroup value={sc} onValueChange={(v) => setReach(app, id, pd, v as Scope)}>
            {#each reaches as x (x)}
              {@const [b, sub] = words(x)}
              <DropdownMenu.RadioItem class="pi r10ri" value={x} closeOnSelect>
                {#snippet children({ checked })}
                  <span class="r10ck">{#if checked}<Icon name="check" size={14} />{/if}</span><ReachBars scope={x} /><span class="r10rt"><b>{b}</b><small>{sub}</small></span>
                {/snippet}
              </DropdownMenu.RadioItem>
            {/each}
          </DropdownMenu.RadioGroup>
          {#if full}
            <DropdownMenu.Separator class="sepr" />
            <DropdownMenu.Item class="pi r10more" onSelect={onMore}>{WT10.moreWays}</DropdownMenu.Item>
          {/if}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  {/if}
</div>

<style>
  :global(.pop.r10menu) .r10rt small { white-space:normal; overflow-wrap:anywhere; }
</style>
