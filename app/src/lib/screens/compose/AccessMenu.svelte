<script lang="ts" module>
  /** How long Full access is held before it is chosen. */
  export const HOLD_MS = 600;
</script>

<script lang="ts">
  // The access menu (POLISH.md 63): each level on two lines, its name in its colour beside its icon in a small tinted
  // tile, and one line on what it does in this engine (ACCESS_LINE). Full access is a key you hold, as for anything that
  // cannot be undone: a press alone does nothing, a hold of HOLD_MS chooses it, by the pointer and by Enter or Space.
  // Used by the composer and by New thread's access key. At its foot, the note on what this agent really does at the
  // level chosen now, where it cannot be held to it (AccessNote, AGENTS-A.md and AGENTS-B.md).
  import { Popover } from 'bits-ui';
  import { tick } from 'svelte';
  import type { Access, Agent } from '../../protocol/types';
  import { ACCESS_LEVELS } from '../../protocol/types';
  import AccessChip, { ACCESS_LOOK } from '../../ui/AccessChip.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import { byKey } from '../../ui/input';
  import { W, accessName } from '../../words';
  import { ACCESS_LINE, WC } from '../../words-compose';
  import { focusChosen, menuKeys } from './nav';
  import AccessNote from '../../ui/AccessNote.svelte';

  let { access, agent, onPick, cls = 'chip acck k', side = 'top', align = 'start' }: { access: Access; agent: Agent | undefined; onPick: (a: Access) => void; cls?: string; side?: 'top' | 'bottom'; align?: 'start' | 'end' } = $props();
  let open = $state(false);
  let root: HTMLElement | null = $state(null);
  let holding = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  function choose(a: Access) {
    open = false;
    if (a !== access) onPick(a);
  }
  function holdStart() {
    if (access === 'fullAccess') return choose('fullAccess');
    clearTimeout(timer);
    holding = true;
    timer = setTimeout(() => {
      holding = false;
      choose('fullAccess');
    }, HOLD_MS);
  }
  function holdEnd() {
    clearTimeout(timer);
    holding = false;
  }
  $effect(() => {
    if (!open) holdEnd();
  });
  const isHoldKey = (e: KeyboardEvent) => e.key === 'Enter' || e.key === ' ';
</script>

<Popover.Root bind:open>
  <Popover.Trigger class="{cls} accm" aria-label={W.accessLevel + ' · ' + accessName(access)} aria-haspopup="dialog" data-tip={open ? undefined : ACCESS_LINE[access]}>
    <AccessChip {access} /><Icon name="chevron-down" size={13} class="chev" />
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content
      class={byKey() ? 'pop amenu still' : 'pop amenu'}
      {side}
      {align}
      sideOffset={6}
      collisionPadding={8}
      aria-label={W.accessLevel}
      bind:ref={root}
      onOpenAutoFocus={(e) => {
        e.preventDefault();
        void tick().then(() => focusChosen(root));
      }}
      onkeydown={(e) => menuKeys(e, root)}
    >
      <div role="radiogroup" aria-label={W.accessLevel}>
        {#each ACCESS_LEVELS as a (a)}
          {@const look = ACCESS_LOOK[a]}
          {@const full = a === 'fullAccess'}
          {#if full}<div class="sepr"></div>{/if}
          <button
            class="pi lvrow k lv-{look.tone}"
            class:holding={full && holding}
            data-mi
            role="radio"
            aria-checked={a === access}
            data-tip={full && access !== a ? WC.holdTip : undefined}
            onclick={(e) => (full ? e.preventDefault() : choose(a))}
            onpointerdown={full ? (e) => e.button === 0 && holdStart() : undefined}
            onpointerup={full ? holdEnd : undefined}
            onpointerleave={full ? holdEnd : undefined}
            onpointercancel={full ? holdEnd : undefined}
            onkeydown={full ? (e) => { if (isHoldKey(e)) { e.preventDefault(); if (!e.repeat) holdStart(); } } : undefined}
            onkeyup={full ? (e) => isHoldKey(e) && holdEnd() : undefined}
            onblur={full ? holdEnd : undefined}
          >
            <span class="lvt lv-{look.tone}" aria-hidden="true"><Icon name={look.icon} size={15} /></span>
            <span class="lvw"><b class="lvn">{accessName(a)}</b><span class="lvl">{ACCESS_LINE[a]}</span></span>
            {#if a === access}<Icon name="check" size={14} class="tick" />{:else if full}<Kbd k={holding ? WC.holding : WC.hold} cap />{/if}
          </button>
        {/each}
      </div>
      <AccessNote {agent} {access} menu />
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>
