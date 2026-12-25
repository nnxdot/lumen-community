<script lang="ts">
  // A paired phone whose computer does not answer (REMOTE.md; polish10-phone p8): what it shows is not live, the
  // likely causes as rows, Try again and Forget this computer. Before the first answer it says it is connecting. It
  // tries again by itself when the app comes to the front and while it is in front (the shell's work), and says so;
  // Try again asks now. On an open Fold the words sit on the left page and the computer with its keys on the right,
  // so nothing crosses the fold.
  import { onMount } from 'svelte';
  import { useApp } from '../state/context';
  import Mark from '../ui/Mark.svelte';
  import Icon from '../ui/Icon.svelte';
  import type { Shell } from '../shell/types';
  import { W } from '../words';
  import { WP } from '../words-phone';
  import { WR } from '../words-reach';
  import { WAB } from '../words-about';

  let { mode, shell, onLeave }: { mode: 'unreachable' | 'connecting'; shell?: Shell; onLeave?: (why: 'forgot' | 'removed' | 'unpaired' | 'demo') => void } = $props();
  const app = useApp();
  // Round 15 (lane about): before the computer's name is known, it is "your computer", never "this computer".
  const name = $derived(app.machineName || app.machines.find((m) => m.self)?.name || WAB.yourComputer);
  // The computer's picture by its kind, where this phone knew it before the connection went.
  const os = $derived(app.machines.find((m) => m.self)?.os);
  const pc = $derived(os === 'linux' ? 'server' : os === 'windows' ? 'monitor' : 'laptop');
  const causes: [string, string][] = [
    ['wifi', WP.cantReachWhy[0]],
    ['moon', WP.cantReachWhy[1]],
    ['monitor', WP.cantReachWhy[2]],
  ];
  const foldQ = matchMedia('(min-width: 680px)');
  let wide = $state(foldQ.matches);
  onMount(() => {
    const on = () => (wide = foldQ.matches);
    foldQ.addEventListener('change', on);
    return () => foldQ.removeEventListener('change', on);
  });
  let asking = $state(false);
  let sure = $state(false);
  function again() {
    asking = true;
    app.engine.reconnect?.();
    setTimeout(() => (asking = false), 1000);
  }
  async function forget() {
    try {
      await shell?.forget();
    } catch {
      /* forgotten here all the same */
    }
    onLeave?.('forgot');
  }
</script>

{#snippet words()}
  <div class="mark">
    <Mark size={40} />
    <span class="sr">{W.app}</span>
  </div>
  {#if mode === 'connecting'}
    <h1 class="tt bidi">{WP.connecting(name)}</h1>
  {:else}
    <h1 class="tt bidi">{WP.cantReach(name)}</h1>
    <p>{WR.cantReachLead(name)}</p>
    <h2 class="rgh">{WR.mostLikely}</h2>
    <ul class="causes">
      {#each causes as [icon, w] (w)}<li><span class="cic" aria-hidden="true"><Icon name={icon} size={17} /></span><span>{w}</span></li>{/each}
    </ul>
  {/if}
{/snippet}

{#snippet keys()}
  {#if sure}
    <div class="err note" role="alert"><Icon name="circle-alert" size={16} /><span>{WP.forgetText(name)}</span></div>
    <button class="big red k" onclick={forget}>{WP.forget}</button>
    <button class="big no k" onclick={() => (sure = false)}>{W.cancel}</button>
  {:else}
    {#if mode === 'unreachable'}
      <button class="big yes k" aria-disabled={asking} onclick={again}><Icon name="refresh-cw" size={18} />{asking ? WP.tryingAgain : WP.tryAgain}</button>
    {/if}
    <button class="big no red k" onclick={() => (sure = true)}>{WP.forget}</button>
  {/if}
{/snippet}

{#if wide}
  <div class="fd reachfd" data-dev="fold">
    <div class="half ph l">
      <div class="reach" role={mode === 'unreachable' ? 'alert' : 'status'}>{@render words()}</div>
    </div>
    <div class="seam plain" aria-hidden="true"></div>
    <div class="half ph r">
      <div class="reach">
        <span class="grow"></span>
        <div class="who">
          <span class="pcic" aria-hidden="true"><Icon name={pc} size={24} /></span>
          <b class="bidi">{name}</b>
          <span class="st"><i class:on={mode === 'connecting'}></i>{mode === 'connecting' ? WP.connecting() : WR.notAnswering}</span>
          {#if mode === 'unreachable'}<small>{WR.triesBySelf}</small>{/if}
        </div>
        <span class="grow"></span>
        <div class="keys">{@render keys()}</div>
      </div>
    </div>
  </div>
{:else}
  <div class="ph" data-dev="phone">
    <div class="reach" role={mode === 'unreachable' ? 'alert' : 'status'}>
      {@render words()}
      <span class="grow"></span>
      {#if mode === 'unreachable' && !sure}<small class="self">{WR.triesBySelf}</small>{/if}
      {@render keys()}
    </div>
  </div>
{/if}
