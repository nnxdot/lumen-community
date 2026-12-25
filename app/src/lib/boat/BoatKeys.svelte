<script lang="ts">
  // Round 26, lane boat: a running sandbox's two keys, on its card and its row. Desktop runs `boat desktop` on the
  // computer (its browser opens the desktop), so only the computer itself shows it. Stop asks first, in place: the keys
  // give way to "Stop import-test?" with Keep it and Stop it.
  import { tick } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import { active, linked } from './activity';
  import { useApp } from '../state/context';
  import type { BoatSandbox } from '../protocol/types-boat';
  import { boatOf } from './store.svelte';
  import { WB } from '../words-r26-boat';

  let { sb, role, onasking }: { sb: BoatSandbox; role?: 'menuitem'; onasking?: (asking: boolean) => void } = $props();
  const app = useApp();
  const st = boatOf(app);
  let asking = $state(false);
  let busy = $state(false);
  let cancel: HTMLButtonElement | undefined = $state();
  let trigger: HTMLButtonElement | undefined = $state();
  const thread = $derived(asking ? linked(sb, app.shells) : undefined);
  const ask = async (v: boolean) => {
    asking = v;
    onasking?.(v);
    await tick();
    (v ? cancel : trigger)?.focus();
  };

  async function desktop() {
    busy = true;
    try {
      await st.desktop(sb.id);
      app.say(WB.desktopOpened(sb.name));
    } catch (e) {
      app.fail(e);
    } finally {
      busy = false;
    }
  }
  async function stop() {
    busy = true;
    try {
      await st.stop(sb.id);
      app.say(WB.stopping(sb.name));
    } catch (e) {
      app.fail(e);
    } finally {
      busy = false;
      ask(false);
    }
  }
</script>

{#if sb.running}
  {#if asking}
    <span class="bt-ask" role="group" aria-label={WB.stopAsk(sb.name)}>
      <span class="bt-askw"><b class="bidi">{WB.stopAsk(sb.name)}</b><span>{thread && active(thread) ? WB.interrupt(app.agentName(thread.agentId)) : WB.stopRisk}</span></span>
      <button class="btn out sm k" {role} bind:this={cancel} disabled={busy} onclick={() => ask(false)}>{WB.keep}</button>
      <button class="btn danger sm k bt-stopyes" {role} disabled={busy} onclick={stop}>{WB.stopYes}</button>
    </span>
  {:else}
    <span class="bt-keys">
      {#if !app.client && sb.desktop}<button class="btn pri sm k bt-desk" {role} disabled={busy} data-tip={WB.desktopTip(sb.name)} onclick={desktop}><Icon name="monitor" size={15} />{WB.desktop}</button>{/if}
      <button class="btn out sm k bt-stop" bind:this={trigger} {role} disabled={busy} onclick={() => ask(true)}><Icon name="square" size={12} />{WB.stop}</button>
    </span>
  {/if}
{/if}
