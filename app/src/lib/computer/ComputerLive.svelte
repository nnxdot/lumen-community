<script lang="ts">
  // r27-computer (item 76, drawing 14 "While it works"): the live card in a thread while its agent (or bot) uses an
  // app: the red dot, Using <app>, the computer and the time so far, Stop; a small live picture of the app's window
  // (the last look), and the steps, oldest first, the one it is on last. Mounted under the thread's live reply: see the
  // lane's report.
  // r29-computer (item 128): when the turn ends (finished, failed or stopped) the engine ends the use on every device,
  // and the card settles into its done state under the reply it stood in: a still dot, "Used <app>", the time it took,
  // no timer and no Stop. `entryId` is the reply the card is under; without it, the thread's last reply.
  import { visibleInterval } from '../ui/visible-interval';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { cu, doneIn, follow, liveIn, stop } from './store.svelte';
  import { WCU } from './words-r27-computer';
  import { WCU29 } from './words-r29-computer';
  import './computer.css';

  let { threadId, entryId }: { threadId: string; entryId?: string } = $props();
  const app = useApp();
  $effect(() => follow(app));
  const live = $derived(cu.state ? liveIn(threadId) : undefined);
  const under = $derived(entryId ?? (app.detail?.id === threadId ? app.detail.lastAgent?.id : undefined));
  const ended = $derived(!live && cu.state && under ? doneIn(threadId, under) : undefined);
  const l = $derived(live ?? ended);
  const computer = $derived(app.machineName || app.machines.find((m) => m.self)?.name || '');
  let now = $state(Date.now());
  $effect(() => {
    if (!live) return;
    return visibleInterval(() => (now = Date.now()), 1000);
  });
  const clock = (ms: number) => {
    const s = Math.max(0, Math.floor(ms / 1000));
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
  };
</script>

{#if l}
  <div class={['culive', !live && 'done']} role="group" aria-label={live ? WCU.using(l.app) : WCU29.done(l.app)} data-thread={l.threadId}>
    <div class="culh">
      <span class={['curec', !live && 'done']} aria-hidden="true"></span>
      <b class="ell bidi">{live ? WCU.using(l.app) : WCU29.used(l.app)}</b>
      <span class="m2 num">{WCU.onComputer(computer)} · {clock((live ? now : (l.endedAt ?? l.startedAt)) - l.startedAt)}</span>
      <span class="sp"></span>
      {#if live}<button class="custop k" aria-label={WCU.stopIt(l.who, l.app)} onclick={() => stop(app, l.threadId)}><Icon name="circle-stop" size={14} />{WCU.stop}</button>{/if}
    </div>
    {#if l.picture}<img class="cushot" src={l.picture} alt={WCU.picture(l.app)} draggable="false" />{/if}
    {#if l.steps.length}
      <ol class="custeps">
        {#each l.steps as st, i (i)}
          <li class={st.state}>
            {#if st.state === 'now'}<span class="cuspin" aria-hidden="true"></span>{:else if st.state === 'failed'}<Icon name="circle-x" size={13} />{:else}<span class="cudone"><Icon name="check" size={13} /></span>{/if}
            <span class="bidi">{st.text}</span>
          </li>
        {/each}
      </ol>
    {/if}
  </div>
{/if}
