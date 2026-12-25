<script lang="ts">
  // Round 26 (Sam's 33, drawing r26-notes/3-phone-offline.html): one line above a thread's message box while its
  // computer is away, "2 wait for DESKTOP-G9DMN3G", counting every message, queue change and answer of this thread in
  // the outbox (offline/outbox.svelte.ts). Pressed, it opens the list of them: on a phone and the Fold a sheet, on a
  // computer a pop-up over the line (WaitList). Online it shows only for one that was refused or is too old to send,
  // so a message on its way for a moment draws nothing.
  import { Popover } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import PSheet from '../screens/compose/PSheet.svelte';
  import { byKey } from '../ui/input';
  import type { Away } from './away.svelte';
  import type { OutEntry } from './outbox.svelte';
  import { awayNow } from './reach';
  import WaitList from './WaitList.svelte';
  import { WC26 } from '../words-r26-composer';

  let { id, list }: { id: string; list: OutEntry[] } = $props();
  const app = useApp();
  const away = $derived(app.away as Away | null);
  const a = $derived(awayNow(app, id));
  const name = $derived(a?.name ?? away?.nameOf(list[0]?.machineId) ?? '');
  const going = $derived(list.filter((e) => e.state === 'waiting' || e.state === 'sending').length);
  const bad = $derived(list.length - going);
  const shown = $derived(bad > 0 || (!!a && going > 0));
  const words = $derived(going ? WC26.waitFor(going, name) : WC26.notSentN(bad));
  const touch = $derived(app.layout !== 'computer');
  let open = $state(false);
  let line: HTMLElement | undefined = $state();
  $effect(() => {
    if (!shown) open = false;
  });
  const retry = () => {
    if (a?.kind === 'phone') app.engine.reconnect?.();
    away?.outbox.pump();
  };
</script>

{#if shown}
  {#if touch}
    <button class="owl k" class:bad={!going} bind:this={line} aria-haspopup="dialog" aria-expanded={open} aria-label={WC26.openWaiting(going || bad, name)} onclick={() => (open = true)}>
      <Icon name={going ? 'clock' : 'circle-alert'} size={15} /><span class="owlt ell">{words}</span><Icon name="chevron-up" size={14} class="owlc" />
    </button>
    {#if open}
      <PSheet title={WC26.waitingFor(name)} from={line} onClose={() => (open = false)}>
        <WaitList {list} {name} onRetry={retry} onClose={() => (open = false)} />
      </PSheet>
    {/if}
  {:else}
    <Popover.Root bind:open>
      <Popover.Trigger class="owl k {going ? '' : 'bad'}" aria-label={WC26.openWaiting(going || bad, name)}>
        <Icon name={going ? 'clock' : 'circle-alert'} size={15} /><span class="owlt ell">{words}</span><Icon name="chevron-up" size={14} class="owlc" />
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content class={byKey() ? 'pop owpop still' : 'pop owpop'} side="top" align="start" sideOffset={6} collisionPadding={8} aria-label={WC26.waitingFor(name)}>
          <h5 class="owph ell">{WC26.waitingFor(name)}</h5>
          <WaitList {list} {name} onRetry={retry} onClose={() => (open = false)} />
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  {/if}
{/if}
