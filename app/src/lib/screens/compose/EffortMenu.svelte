<script lang="ts">
  // Round 15 (lane keys, r15-swap/5-effort-menu-plain.png): effort as its own key in the message box, between the
  // agent's key and the access key: a small level icon (three bars, lit by where the level stands among the model's
  // own) and the level's name. Its menu: "Effort for <model>", then the model's levels by name only, in its order, a
  // tick on the chosen one; nothing under or beside the names. Where the model has no levels, or the agent no effort
  // setting, there is no key (effortLevels gives []). The arrow keys move through the rows (nav.ts); a choice closes it.
  import { Popover } from 'bits-ui';
  import { tick } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { byKey } from '../../ui/input';
  import { effortName } from '../../words-compose';
  import { focusChosen, menuKeys } from './nav';
  import { barsLit, effortLevels } from './effort-key';
  import { WK } from './words-keys';
  import './effort-key.css';

  let {
    agentId,
    model,
    effort,
    cls = 'effk k',
    side = 'top',
    align = 'start',
    onEffort,
  }: {
    agentId: string | undefined;
    model?: string;
    effort?: string;
    cls?: string;
    side?: 'top' | 'bottom' | 'right';
    align?: 'start' | 'end';
    onEffort: (e: string) => void;
  } = $props();
  const app = useApp();
  let open = $state(false);
  let root: HTMLElement | null = $state(null);
  const agent = $derived(app.agent(agentId));
  const levels = $derived(effortLevels(agent, model));
  const chosen = $derived(effort && levels.includes(effort) ? effort : undefined);
  const word = $derived(chosen ? effortName(chosen) : WK.byDefault);
  const lit = $derived(barsLit(chosen, levels));
  const whose = $derived(app.modelName(agentId ?? '', model ?? agent?.defaultModel) ?? agent?.name ?? '');
  const label = $derived(chosen ? WK.effortKey(word) : WK.defaultTip);
  // Round 26 (Sam's 5: "closing that modal should be manual"): a level chosen keeps it open; Esc, a press outside or
  // its key again closes it.
  function pick(ef: string) {
    if (ef !== effort) onEffort(ef);
  }
</script>

{#if levels.length}
  <Popover.Root bind:open>
    <Popover.Trigger class={cls} aria-label={label} aria-haspopup="dialog" data-tip={open ? undefined : label}>
      <svg class="ebars" class:dflt={!lit} viewBox="0 0 15 15" width="15" height="15" aria-hidden="true">
        <rect x="1.5" y="9" width="3" height="4.5" rx="1" class:on={lit >= 1} />
        <rect x="6" y="5.5" width="3" height="8" rx="1" class:on={lit >= 2} />
        <rect x="10.5" y="1.5" width="3" height="12" rx="1" class:on={lit >= 3} />
      </svg>
      <span class="effw">{word}</span>
      <Icon name="chevron-down" size={13} class="chev" />
    </Popover.Trigger>
    <Popover.Portal>
      <Popover.Content
        class={byKey() ? 'pop emenu still' : 'pop emenu'}
        {side}
        {align}
        sideOffset={6}
        collisionPadding={8}
        aria-label={WK.effortFor(whose)}
        bind:ref={root}
        onOpenAutoFocus={(e) => {
          e.preventDefault();
          void tick().then(() => focusChosen(root));
        }}
        onkeydown={(e) => menuKeys(e, root)}
      >
        <div class="pgh" id="em-head">{WK.effortFor(whose)}</div>
        <div role="radiogroup" aria-labelledby="em-head">
          {#each levels as ef (ef)}
            <button class="pi k" data-mi role="radio" aria-checked={ef === chosen} onclick={() => pick(ef)}>
              <span class="ell">{effortName(ef)}</span>
              <span class="sp"></span>
              {#if ef === chosen}<Icon name="check" size={14} class="tick" />{:else}<span class="etick" aria-hidden="true"></span>{/if}
            </button>
          {/each}
        </div>
      </Popover.Content>
    </Popover.Portal>
  </Popover.Root>
{/if}
